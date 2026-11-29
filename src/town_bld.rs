//! The town's buildings: a kit of walls with real openings, windows with rooms behind them, doors,
//! porches, balconies and slate roofs, and the houses put together from it.
use crate::mesh::*;
use crate::render::ModelDesc;
use crate::texgen::*;
use crate::town::*;
use crate::town_mesh::slab;
use crate::util::*;
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};

pub(crate) fn desc(b: MeshBuilder) -> ModelDesc {
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}
pub(crate) fn rot_y(a: f32) -> Mat4 {
    Mat4::from_rotation_y(a)
}
fn hf(seed: u32, k: i32) -> f32 {
    h01(hash2i(seed as i32, k, 9173))
}
/// A colour with the number of a room in its alpha (the shader lights each room on its own).
fn room_col(c: [f32; 3], room: u8) -> [u8; 4] {
    let mut o = rgb(c[0], c[1], c[2]);
    o[3] = room.clamp(1, 250);
    o
}

// ------------------------------------------------------------------------------------------------ walls
#[derive(Clone, Copy)]
pub(crate) struct Op {
    pub x0: f32,
    pub x1: f32,
    pub y0: f32,
    pub y1: f32,
}
pub(crate) fn op(cx: f32, w: f32, y0: f32, y1: f32) -> Op {
    Op { x0: cx - w * 0.5, x1: cx + w * 0.5, y0, y1 }
}

/// A stretch of wall in its own frame (x along it, y up, the surface at z = 0 facing +z) with
/// rectangular openings; the reveals of the openings go `depth` into the wall.
pub(crate) fn wall(b: &mut MeshBuilder, x0: f32, x1: f32, y0: f32, y1: f32, ops: &[Op], depth: f32) {
    let mut xs = vec![x0, x1];
    let mut ys = vec![y0, y1];
    let inside = |o: &Op| o.x1 > x0 && o.x0 < x1 && o.y1 > y0 && o.y0 < y1;
    for o in ops.iter().filter(|o| inside(o)) {
        xs.extend_from_slice(&[o.x0.max(x0), o.x1.min(x1)]);
        ys.extend_from_slice(&[o.y0.max(y0), o.y1.min(y1)]);
    }
    xs.sort_by(|a, c| a.total_cmp(c));
    xs.dedup_by(|a, c| (*a - *c).abs() < 1e-4);
    ys.sort_by(|a, c| a.total_cmp(c));
    ys.dedup_by(|a, c| (*a - *c).abs() < 1e-4);
    for j in 0..ys.len() - 1 {
        for i in 0..xs.len() - 1 {
            let (cx, cy) = ((xs[i] + xs[i + 1]) * 0.5, (ys[j] + ys[j + 1]) * 0.5);
            if ops.iter().any(|o| cx > o.x0 && cx < o.x1 && cy > o.y0 && cy < o.y1) {
                continue;
            }
            let mut vv = |b: &mut MeshBuilder, x: f32, y: f32| b.v(Vec3::new(x, y, 0.0), Vec3::Z, Vec2::new(x, y));
            let (a, c, d, e) = (vv(b, xs[i], ys[j]), vv(b, xs[i + 1], ys[j]), vv(b, xs[i + 1], ys[j + 1]), vv(b, xs[i], ys[j + 1]));
            b.quad_idx(a, c, d, e);
        }
    }
    if depth > 0.0 {
        for o in ops.iter().filter(|o| inside(o)) {
            let (l, r, lo, hi, d) = (o.x0, o.x1, o.y0, o.y1, depth);
            b.quad(Vec3::new(l, lo, 0.0), Vec3::new(l, lo, -d), Vec3::new(l, hi, -d), Vec3::new(l, hi, 0.0));
            b.quad(Vec3::new(r, lo, -d), Vec3::new(r, lo, 0.0), Vec3::new(r, hi, 0.0), Vec3::new(r, hi, -d));
            b.quad(Vec3::new(l, lo, 0.0), Vec3::new(r, lo, 0.0), Vec3::new(r, lo, -d), Vec3::new(l, lo, -d));
            b.quad(Vec3::new(l, hi, -d), Vec3::new(r, hi, -d), Vec3::new(r, hi, 0.0), Vec3::new(l, hi, 0.0));
        }
    }
}

/// The four walls of a box of half extents (hx, hz): `f(b, side, half width)` is called in each
/// wall's own frame. Sides: 0 front (+z), 1 back, 2 right (+x), 3 left.
pub(crate) fn faces(b: &mut MeshBuilder, hx: f32, hz: f32, mut f: impl FnMut(&mut MeshBuilder, usize, f32)) {
    for (side, m, w) in [(0, translate(0.0, 0.0, hz), hx), (1, translate(0.0, 0.0, -hz) * rot_y(PI), hx), (2, translate(hx, 0.0, 0.0) * rot_y(FRAC_PI_2), hz), (3, translate(-hx, 0.0, 0.0) * rot_y(-FRAC_PI_2), hz)] {
        b.with(m, |b| f(b, side, w));
    }
}

// ------------------------------------------------------------------------------------------------ windows
pub(crate) struct Win {
    pub w: f32,
    pub h: f32,
    pub depth: f32,
    pub frame: [u8; 4],
    /// 0 two leaves and a vent pane, 1 a wide leaf and a narrow one, 2 one small pane, 3 many small panes in steel
    pub kind: u8,
    pub sill: bool,
}

const PAPER: [[f32; 3]; 7] = [[0.62, 0.55, 0.4], [0.42, 0.52, 0.5], [0.66, 0.6, 0.52], [0.5, 0.42, 0.4], [0.55, 0.6, 0.45], [0.7, 0.62, 0.42], [0.45, 0.5, 0.6]];
const DRAPE: [[f32; 3]; 6] = [[0.92, 0.9, 0.84], [0.75, 0.6, 0.25], [0.5, 0.2, 0.16], [0.3, 0.42, 0.3], [0.8, 0.78, 0.7], [0.4, 0.44, 0.6]];

/// A window in its opening: the origin is the middle of the opening, on the surface of the wall.
/// Near by it is a timber frame with glass, a tin sill, and a room behind; further off the room is
/// a flat pane; furthest it is a pane on the wall itself (and the wall has no opening).
pub(crate) fn window(b: &mut MeshBuilder, wn: &Win, lod: usize, room: u8, seed: u32) {
    let (hw, hh, d) = (wn.w * 0.5, wn.h * 0.5, wn.depth);
    let pane = room_col([0.15, 0.18, 0.21], room);
    if lod >= 2 {
        // far off: the dark of the room, and a pane over it that still throws back the sky
        b.mat(L_WHITE, M_ROOM, pane, 0.2);
        b.quad(Vec3::new(-hw, -hh, 0.015), Vec3::new(hw, -hh, 0.015), Vec3::new(hw, hh, 0.015), Vec3::new(-hw, hh, 0.015));
        b.mat(L_WHITE, M_GLASS, rgb(0.1, 0.12, 0.13), 0.05);
        b.quad(Vec3::new(-hw, -hh, 0.03), Vec3::new(hw, -hh, 0.03), Vec3::new(hw, hh, 0.03), Vec3::new(-hw, hh, 0.03));
        return;
    }
    if wn.sill {
        b.mat(L_PAINT, M_DEFAULT, rgb(0.6, 0.61, 0.62), 0.42);
        b.uv_scale = 0.7;
        b.with(translate(0.0, -hh, 0.0) * Mat4::from_rotation_x(0.14), |b| b.boxx(Vec3::new(0.0, 0.0, -d * 0.5 + 0.045), Vec3::new(hw + 0.045, 0.008, d * 0.5 + 0.055)));
    }
    let zf = -d + 0.05;
    let bar = 0.032;
    b.mat(if wn.kind == 3 { L_RUSTPAINT } else { L_PAINTED }, M_DEFAULT, wn.frame, 0.0);
    b.uv_scale = 1.0;
    b.uv_off = Vec2::new(hf(seed, 1) * 3.0, hf(seed, 2) * 3.0);
    b.boxx(Vec3::new(0.0, hh - bar, zf), Vec3::new(hw, bar, 0.035));
    b.boxx(Vec3::new(0.0, -hh + bar, zf), Vec3::new(hw, bar, 0.035));
    b.boxx(Vec3::new(-hw + bar, 0.0, zf), Vec3::new(bar, hh, 0.035));
    b.boxx(Vec3::new(hw - bar, 0.0, zf), Vec3::new(bar, hh, 0.035));
    match wn.kind {
        0 | 1 => {
            let mx = if wn.kind == 1 { hw * 0.32 } else { 0.0 };
            b.boxx(Vec3::new(mx, 0.0, zf), Vec3::new(bar * 0.9, hh, 0.03));
            if lod == 0 {
                // the vent pane at the top of the narrower leaf
                b.boxx(Vec3::new((mx + hw) * 0.5, hh - wn.h * 0.3, zf), Vec3::new((hw - mx) * 0.5, bar * 0.75, 0.028));
            }
        }
        3 => {
            let (nx, ny) = (((wn.w / 0.55).round() as i32).max(2), ((wn.h / 0.6).round() as i32).max(2));
            for i in 1..nx {
                b.boxx(Vec3::new(-hw + wn.w * i as f32 / nx as f32, 0.0, zf), Vec3::new(0.016, hh, 0.02));
            }
            if lod == 0 {
                for j in 1..ny {
                    b.boxx(Vec3::new(0.0, -hh + wn.h * j as f32 / ny as f32, zf), Vec3::new(hw, 0.016, 0.02));
                }
            }
        }
        _ => {}
    }
    b.uv_off = Vec2::ZERO;
    let q = |b: &mut MeshBuilder, z: f32| b.quad(Vec3::new(-hw, -hh, z), Vec3::new(hw, -hh, z), Vec3::new(hw, hh, z), Vec3::new(-hw, hh, z));
    if lod == 1 {
        // the room as a flat back wall a little way in, a net curtain across half of it, glass in front
        let paper = PAPER[(seed as usize / 3) % PAPER.len()];
        b.mat(L_WHITE, M_ROOM, room_col([paper[0] * 0.5, paper[1] * 0.5, paper[2] * 0.5], room), 0.9);
        q(b, zf - 0.3);
        if seed % 6 != 0 {
            let drape = DRAPE[(seed as usize / 7) % DRAPE.len()];
            b.mat(L_CANVAS, M_ROOM, room_col(drape, room), 0.0);
            b.uv_scale = 2.0;
            let sx = if seed % 2 == 0 { -1.0 } else { 1.0 };
            let cw = hw * (0.45 + 0.5 * hf(seed, 5));
            b.quad(Vec3::new(sx * hw - cw.min(hw) * (sx + 1.0), -hh, zf - 0.08), Vec3::new(sx * hw - cw.min(hw) * (sx - 1.0), -hh, zf - 0.08), Vec3::new(sx * hw - cw.min(hw) * (sx - 1.0), hh, zf - 0.08), Vec3::new(sx * hw - cw.min(hw) * (sx + 1.0), hh, zf - 0.08));
        }
        b.mat(L_WHITE, M_GLASS, rgb(0.1, 0.12, 0.13), 0.05);
        q(b, zf);
        return;
    }
    b.mat(L_WHITE, M_GLASS, rgb(0.1, 0.12, 0.13), 0.05);
    q(b, zf);
    // the room: a shallow box behind the wall, wider and taller than the opening
    let (z0, z1) = (-d - 0.03, -d - 1.35);
    let (rw, r0, r1) = (hw + 0.55, -hh - 0.85, hh + 0.3);
    let paper = PAPER[(seed as usize / 3) % PAPER.len()];
    b.mat(L_CANVAS, M_ROOM, room_col(paper, room), 0.9);
    b.uv_scale = 0.9;
    b.quad(Vec3::new(-rw, r0, z1), Vec3::new(rw, r0, z1), Vec3::new(rw, r1, z1), Vec3::new(-rw, r1, z1));
    b.quad(Vec3::new(-rw, r0, z0), Vec3::new(-rw, r0, z1), Vec3::new(-rw, r1, z1), Vec3::new(-rw, r1, z0));
    b.quad(Vec3::new(rw, r0, z1), Vec3::new(rw, r0, z0), Vec3::new(rw, r1, z0), Vec3::new(rw, r1, z1));
    b.mat(L_WHITE, M_ROOM, room_col([0.72, 0.7, 0.64], room), 0.9);
    b.quad(Vec3::new(-rw, r1, z1), Vec3::new(rw, r1, z1), Vec3::new(rw, r1, z0), Vec3::new(-rw, r1, z0));
    b.mat(L_PLANKS, M_ROOM, room_col([0.4, 0.28, 0.2], room), 0.0);
    b.quad(Vec3::new(-rw, r0, z0), Vec3::new(rw, r0, z0), Vec3::new(rw, r0, z1), Vec3::new(-rw, r0, z1));
    // the inside of the outer wall, round the opening (it is what the eye meets when looking along the street)
    b.mat(L_CANVAS, M_ROOM, room_col(paper, room), 0.9);
    b.quad(Vec3::new(rw, r0, z0), Vec3::new(hw, r0, z0), Vec3::new(hw, r1, z0), Vec3::new(rw, r1, z0));
    b.quad(Vec3::new(-hw, r0, z0), Vec3::new(-rw, r0, z0), Vec3::new(-rw, r1, z0), Vec3::new(-hw, r1, z0));
    // curtains: none, a pair drawn back, net across the whole window, or a half curtain on a wire
    let style = seed % 6;
    let drape = DRAPE[(seed as usize / 7) % DRAPE.len()];
    let zc = z0 - 0.06;
    if style == 1 || style == 2 || style == 5 {
        b.mat(L_CANVAS, M_ROOM, room_col(drape, room), 0.0);
        b.uv_scale = 2.0;
        let open = 0.4 + 0.35 * hf(seed, 5);
        for sx in [-1.0f32, 1.0] {
            b.grid(8, 1, sx < 0.0, |u, v| Vec3::new(sx * lerp(hw + 0.05, hw * (1.0 - open), u) + sx * (1.0 - v) * u * hw * 0.1, lerp(-hh - 0.04, hh + 0.04, v), zc + (u * 21.0).sin() * 0.02), |u, v| Vec2::new(u * 0.5, v * wn.h));
        }
    } else if style == 3 {
        b.mat(L_CANVAS, M_ROOM, room_col([0.9, 0.9, 0.86], room), 0.0);
        b.uv_scale = 3.0;
        b.grid(12, 1, false, |u, v| Vec3::new(lerp(-hw - 0.04, hw + 0.04, u), lerp(-hh - 0.04, hh + 0.04, v), zc + (u * 40.0).sin() * 0.012), |u, v| Vec2::new(u * wn.w, v * wn.h));
    } else if style == 4 {
        b.mat(L_CANVAS, M_ROOM, room_col(drape, room), 0.0);
        b.uv_scale = 2.0;
        b.grid(10, 1, false, |u, v| Vec3::new(lerp(-hw - 0.04, hw + 0.04, u), lerp(-hh - 0.04, -hh * 0.05, v), zc + (u * 33.0).sin() * 0.015), |u, v| Vec2::new(u * wn.w, v * hh));
        // and something growing on the sill
        b.mat(L_WHITE, M_ROOM, room_col([0.5, 0.24, 0.14], room), 0.7);
        let px = hw * (hf(seed, 6) - 0.5);
        b.with(translate(px, -hh + 0.01, z0 + 0.02), |b| b.lathe(&[(0.0, 0.0), (0.05, 0.0), (0.07, 0.11), (0.065, 0.11)], 5, false));
        b.mat(L_WHITE, M_ROOM, room_col([0.12, 0.3, 0.1], room), 0.8);
        b.blob(Vec3::new(px, -hh + 0.22, z0 + 0.02), Vec3::new(0.12, 0.11, 0.07), 2, |dd| (dd.x * 9.0).sin() * (dd.y * 7.0).cos() * 0.25);
    }
    // the lamp under the ceiling
    b.mat(L_WHITE, M_ROOM, room_col([1.0, 0.82, 0.5], room), 0.6);
    b.blob(Vec3::new(hw * (hf(seed, 8) - 0.5), hh + 0.05, z0 - 0.6), Vec3::new(0.11, 0.08, 0.11), 2, |_| 0.0);
    if !wn.sill || wn.kind == 3 || wn.h < 1.2 {
        return;
    }
    // the sill indoors: a painted board, standing out into the room
    b.mat(L_WHITE, M_ROOM, room_col([0.8, 0.79, 0.74], room), 0.5);
    b.boxx(Vec3::new(0.0, -hh - 0.02, z0 - 0.08), Vec3::new(hw + 0.06, 0.02, 0.1));
    // who and what is at home
    let home = hash2i(seed as i32, 77, 5123) % 16;
    if home < 3 && style != 3 {
        // somebody standing at the window, looking out or half turned away
        let px = hw * (hf(seed, 31) - 0.5) * if style == 0 || style == 4 { 1.1 } else { 0.45 };
        let tall = 1.52 + 0.22 * hf(seed, 33);
        let wear = [[0.12, 0.12, 0.15], [0.3, 0.12, 0.1], [0.14, 0.2, 0.28], [0.42, 0.4, 0.36], [0.2, 0.26, 0.16]][(seed as usize / 5) % 5];
        let hair = [[0.05, 0.04, 0.03], [0.3, 0.3, 0.3], [0.2, 0.12, 0.06]][(seed as usize / 11) % 3];
        b.with(translate(px, -hh - 0.85, z0 - 0.42 - 0.3 * hf(seed, 32)) * rot_y((hf(seed, 34) - 0.5) * 1.6), |b| {
            b.mat(L_CANVAS, M_ROOM, room_col(wear, room), 0.9);
            b.uv_scale = 2.0;
            b.blob(Vec3::new(0.0, tall * 0.3, 0.0), Vec3::new(0.17, tall * 0.31, 0.12), 2, |_| 0.0);
            b.blob(Vec3::new(0.0, tall * 0.68, 0.0), Vec3::new(0.2, tall * 0.16, 0.12), 3, |_| 0.0);
            b.blob(Vec3::new(0.0, tall * 0.795, 0.0), Vec3::new(0.235, 0.065, 0.1), 2, |_| 0.0);
            for s in [-1.0f32, 1.0] {
                b.blob(Vec3::new(s * 0.245, tall * 0.63, 0.03), Vec3::new(0.055, tall * 0.19, 0.065), 2, |_| 0.0);
            }
            b.mat(L_WHITE, M_ROOM, room_col([0.56, 0.42, 0.34], room), 0.8);
            b.blob(Vec3::new(0.0, tall * 0.855, 0.0), Vec3::new(0.05, 0.06, 0.05), 2, |_| 0.0);
            b.blob(Vec3::new(0.0, tall * 0.935, 0.012), Vec3::new(0.082, 0.105, 0.092), 3, |_| 0.0);
            b.mat(L_WHITE, M_ROOM, room_col(hair, room), 0.9);
            b.blob(Vec3::new(0.0, tall * 0.957, -0.018), Vec3::new(0.09, 0.092, 0.09), 3, |_| 0.0);
        });
    } else if home == 3 && style != 4 {
        // a cat on the sill, watching the street
        let fur = [[0.5, 0.3, 0.12], [0.24, 0.24, 0.26], [0.05, 0.05, 0.05], [0.75, 0.72, 0.66]][(seed as usize / 5) % 4];
        b.mat(L_CANVAS, M_ROOM, room_col(fur, room), 0.9);
        b.uv_scale = 3.0;
        let cx = hw * (hf(seed, 35) - 0.5) * 1.3;
        b.with(translate(cx, -hh, z0 - 0.09) * rot_y((hf(seed, 36) - 0.5) * 1.2), |b| {
            b.blob(Vec3::new(0.0, 0.1, -0.02), Vec3::new(0.075, 0.105, 0.095), 3, |_| 0.0);
            b.blob(Vec3::new(0.0, 0.075, 0.035), Vec3::new(0.06, 0.08, 0.05), 2, |_| 0.0);
            b.blob(Vec3::new(0.0, 0.235, 0.04), Vec3::new(0.052, 0.046, 0.05), 3, |_| 0.0);
            for s in [-1.0f32, 1.0] {
                let ids = [Vec3::new(s * 0.045, 0.262, 0.04), Vec3::new(s * 0.012, 0.272, 0.04), Vec3::new(s * 0.036, 0.315, 0.035)].map(|q| b.v(q, Vec3::Z, Vec2::new(q.x, q.y)));
                b.tri(ids[0], ids[1], ids[2]);
                let ids = [Vec3::new(s * 0.045, 0.262, 0.02), Vec3::new(s * 0.012, 0.272, 0.02), Vec3::new(s * 0.036, 0.315, 0.035)].map(|q| b.v(q, -Vec3::Z, Vec2::new(q.x, q.y)));
                b.tri(ids[0], ids[1], ids[2]);
            }
            b.tube(&[Vec3::new(0.05, 0.03, -0.08), Vec3::new(0.12, 0.025, -0.05), Vec3::new(0.15, 0.025, 0.03), Vec3::new(0.11, 0.03, 0.07)], &|k| 0.016 - 0.002 * k as f32, 3, true);
        });
    } else if home <= 5 {
        // a table at the window and a lamp on it, under a cloth shade
        let tx = hw * (hf(seed, 37) - 0.5);
        b.mat(L_PLANKS, M_ROOM, room_col([0.36, 0.25, 0.16], room), 0.0);
        b.boxx(Vec3::new(tx, -hh - 0.1, z0 - 0.5), Vec3::new(0.45, 0.018, 0.3));
        b.mat(L_WHITE, M_ROOM, room_col([0.2, 0.18, 0.15], room), 0.5);
        b.cyl(Vec3::new(tx + 0.2, -hh - 0.08, z0 - 0.45), Vec3::new(tx + 0.2, -hh + 0.2, z0 - 0.45), 0.014, 0.012, 3, false, false);
        b.with(translate(tx + 0.2, -hh - 0.082, z0 - 0.45), |b| b.lathe(&[(0.0, 0.03), (0.07, 0.0), (0.075, 0.0)], 5, false));
        let shade = [[1.0, 0.62, 0.3], [0.95, 0.85, 0.55], [0.5, 0.75, 0.45], [0.9, 0.4, 0.3]][(seed as usize / 5) % 4];
        b.mat(L_WHITE, M_ROOM, room_col(shade, room), 0.6);
        b.with(translate(tx + 0.2, -hh + 0.18, z0 - 0.45), |b| b.lathe(&[(0.13, 0.0), (0.075, 0.17), (0.0, 0.17)], 6, false));
        // and what was left on the table: a jar, a pile of books
        b.mat(L_WHITE, M_ROOM, room_col([0.5, 0.56, 0.5], room), 0.3);
        b.cyl(Vec3::new(tx - 0.2, -hh - 0.08, z0 - 0.4), Vec3::new(tx - 0.2, -hh + 0.08, z0 - 0.4), 0.045, 0.04, 4, false, true);
        b.mat(L_CANVAS, M_ROOM, room_col([0.3, 0.14, 0.12], room), 0.8);
        b.boxx(Vec3::new(tx - 0.02, -hh - 0.05, z0 - 0.52), Vec3::new(0.09, 0.03, 0.065));
    }
}

/// A door in its opening: the origin is the middle of the threshold, on the surface of the wall.
/// Kinds: 0 a pair of panelled timber leaves under a glazed light, 1 a pair of steel leaves, 2 one steel leaf.
pub(crate) fn door(b: &mut MeshBuilder, w: f32, h: f32, depth: f32, col: [u8; 4], kind: u8, lod: usize, seed: u32) {
    let hw = w * 0.5;
    let zf = -depth + 0.04;
    if lod >= 2 {
        b.mat(if kind == 0 { L_PAINTED } else { L_RUSTPAINT }, M_DEFAULT, col, 0.0);
        b.quad(Vec3::new(-hw, 0.0, 0.015), Vec3::new(hw, 0.0, 0.015), Vec3::new(hw, h, 0.015), Vec3::new(-hw, h, 0.015));
        return;
    }
    b.uv_off = Vec2::new(hf(seed, 11) * 3.0, hf(seed, 12) * 3.0);
    if kind == 0 {
        let lh = h - 0.42;
        b.mat(L_PAINTED, M_DEFAULT, col, 0.0);
        b.uv_scale = 0.9;
        // frame, transom, and the light over the door
        b.boxx(Vec3::new(-hw + 0.035, h * 0.5, zf), Vec3::new(0.035, h * 0.5, 0.045));
        b.boxx(Vec3::new(hw - 0.035, h * 0.5, zf), Vec3::new(0.035, h * 0.5, 0.045));
        b.boxx(Vec3::new(0.0, h - 0.035, zf), Vec3::new(hw, 0.035, 0.045));
        b.boxx(Vec3::new(0.0, lh + 0.03, zf), Vec3::new(hw, 0.03, 0.045));
        b.boxx(Vec3::new(0.0, lh + 0.2, zf), Vec3::new(0.018, 0.17, 0.02));
        // the leaves: one never quite shuts
        for s in [-1.0f32, 1.0] {
            let ajar = if s > 0.0 { 0.0 } else { 0.1 + 0.3 * hf(seed, 13) * (seed % 2) as f32 };
            b.with(translate(s * (hw - 0.07), 0.0, zf) * rot_y(s * ajar), |b| {
                let lw = hw - 0.075;
                b.boxx(Vec3::new(-s * lw * 0.5, lh * 0.5 + 0.01, 0.0), Vec3::new(lw * 0.5, lh * 0.5 - 0.01, 0.022));
                if lod == 0 {
                    for (y0, y1) in [(0.12f32, lh * 0.42), (lh * 0.5, lh - 0.12)] {
                        b.boxx(Vec3::new(-s * lw * 0.5, (y0 + y1) * 0.5, 0.026), Vec3::new(lw * 0.5 - 0.09, (y1 - y0) * 0.5, 0.008));
                    }
                }
            });
        }
        if lod == 0 {
            b.mat(L_WHITE, M_METAL, rgb(0.3, 0.3, 0.3), 0.45);
            b.tube(&[Vec3::new(0.09, lh * 0.5 - 0.12, zf + 0.03), Vec3::new(0.09, lh * 0.5 - 0.1, zf + 0.085), Vec3::new(0.09, lh * 0.5 + 0.1, zf + 0.085), Vec3::new(0.09, lh * 0.5 + 0.12, zf + 0.03)], &|_| 0.011, 4, false);
        }
        b.mat(L_WHITE, M_ROOM, room_col([0.14, 0.16, 0.17], 1 + (seed % 200) as u8), 0.2);
        b.quad(Vec3::new(-hw + 0.07, lh + 0.06, zf - 0.01), Vec3::new(hw - 0.07, lh + 0.06, zf - 0.01), Vec3::new(hw - 0.07, h - 0.07, zf - 0.01), Vec3::new(-hw + 0.07, h - 0.07, zf - 0.01));
    } else {
        b.mat(L_RUSTPAINT, M_DEFAULT, col, 0.0);
        b.uv_scale = 0.45;
        // an angle-iron frame and leaves of sheet, stiffened with flat bar
        let dark = [(col[0] as f32 * 0.7) as u8, (col[1] as f32 * 0.7) as u8, (col[2] as f32 * 0.7) as u8, 255];
        b.boxx(Vec3::new(0.0, h * 0.5, zf), Vec3::new(hw, h * 0.5, 0.012));
        b.col = dark;
        b.boxx(Vec3::new(-hw + 0.03, h * 0.5, zf + 0.02), Vec3::new(0.03, h * 0.5, 0.03));
        b.boxx(Vec3::new(hw - 0.03, h * 0.5, zf + 0.02), Vec3::new(0.03, h * 0.5, 0.03));
        b.boxx(Vec3::new(0.0, h - 0.03, zf + 0.02), Vec3::new(hw, 0.03, 0.03));
        if kind == 1 {
            b.boxx(Vec3::new(0.01, h * 0.5, zf + 0.02), Vec3::new(0.022, h * 0.5 - 0.03, 0.014));
        }
        if lod == 0 {
            for y in [h * 0.22, h * 0.78] {
                b.boxx(Vec3::new(0.0, y, zf + 0.018), Vec3::new(hw - 0.06, 0.028, 0.008));
            }
            let nleaf = if kind == 1 { 2 } else { 1 };
            for k in 0..nleaf {
                let (xa, xb) = if nleaf == 2 { (if k == 0 { -hw + 0.08 } else { 0.05 }, if k == 0 { -0.05 } else { hw - 0.08 }) } else { (-hw + 0.08, hw - 0.08) };
                let (p, q) = if (seed + k) % 2 == 0 { (Vec3::new(xa, h * 0.22, zf + 0.018), Vec3::new(xb, h * 0.78, zf + 0.018)) } else { (Vec3::new(xa, h * 0.78, zf + 0.018), Vec3::new(xb, h * 0.22, zf + 0.018)) };
                let mid = (p + q) * 0.5;
                let ang = (q.y - p.y).atan2(q.x - p.x);
                b.with(Mat4::from_translation(mid) * Mat4::from_rotation_z(ang), |b| b.boxx(Vec3::ZERO, Vec3::new((q - p).length() * 0.5, 0.022, 0.006)));
            }
            // hinges, and the box that hides the padlock
            b.mat(L_RUST, M_METAL, rgb(0.3, 0.24, 0.2), 0.0);
            for s in [-1.0f32, 1.0] {
                for y in [h * 0.18, h * 0.82] {
                    b.cyl(Vec3::new(s * (hw - 0.04), y - 0.07, zf + 0.05), Vec3::new(s * (hw - 0.04), y + 0.07, zf + 0.05), 0.02, 0.02, 4, true, true);
                }
            }
            b.boxx(Vec3::new(if kind == 1 { 0.12 } else { hw - 0.22 }, h * 0.5, zf + 0.04), Vec3::new(0.07, 0.06, 0.03));
        }
    }
    b.uv_off = Vec2::ZERO;
}

/// A porch against a wall (origin on the wall, at the ground, x along the wall): a concrete platform
/// `h` high with steps down from its front, and over it a slab on two pipes, if asked for.
pub(crate) fn porch(b: &mut MeshBuilder, w: f32, d: f32, h: f32, steps: usize, canopy: f32, lod: usize) {
    b.mat(L_CRACKED, M_DEFAULT, rgb(0.9, 0.89, 0.86), 0.0);
    b.uv_scale = 0.5;
    slab(b, Vec3::new(0.0, h, d * 0.5), w * 0.5, d * 0.5, h + 0.5, 0.02);
    for k in 0..steps {
        let y = h * (steps - k) as f32 / (steps + 1) as f32;
        b.uv_off = Vec2::new(k as f32 * 0.37, k as f32 * 0.61);
        slab(b, Vec3::new(0.0, y, d + 0.15 + k as f32 * 0.3), w * 0.5 - 0.1, 0.16, y + 0.5, 0.018);
    }
    b.uv_off = Vec2::ZERO;
    if canopy > 0.0 {
        let cy = h + canopy;
        b.mat(L_CONCRETE, M_DEFAULT, rgb(0.72, 0.71, 0.68), 0.0);
        b.with(translate(0.0, cy, 0.0) * Mat4::from_rotation_x(0.05), |b| {
            slab(b, Vec3::new(0.0, 0.14, d * 0.5 + 0.1), w * 0.5 + 0.2, d * 0.5 + 0.1, 0.14, 0.02);
            // underside, and felt on top
            b.quad(Vec3::new(-w * 0.5 - 0.2, 0.0, 0.0), Vec3::new(w * 0.5 + 0.2, 0.0, 0.0), Vec3::new(w * 0.5 + 0.2, 0.0, d + 0.2), Vec3::new(-w * 0.5 - 0.2, 0.0, d + 0.2));
            b.mat(L_RUBBER, M_DEFAULT, rgb(0.2, 0.2, 0.21), 0.85);
            b.uv_scale = 0.4;
            b.boxx(Vec3::new(0.0, 0.147, d * 0.5 + 0.1), Vec3::new(w * 0.5 + 0.21, 0.008, d * 0.5 + 0.11));
        });
        if lod < 2 {
            b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.5, 0.48, 0.44), 0.0);
            b.uv_scale = 0.5;
            for s in [-1.0f32, 1.0] {
                b.cyl(Vec3::new(s * (w * 0.5 - 0.08), h, d - 0.1), Vec3::new(s * (w * 0.5 - 0.08), cy, d - 0.1), 0.035, 0.035, 5, false, false);
            }
        }
        if lod == 0 {
            // a ribbed rubber mat before the door, never quite square to it
            b.mat(L_RUBBER, M_DEFAULT, rgb(0.17, 0.16, 0.15), 0.9);
            b.uv_scale = 1.0;
            b.with(translate(0.06, h, 0.46) * rot_y(0.07), |b| {
                b.boxx(Vec3::new(0.0, 0.006, 0.0), Vec3::new(0.42, 0.006, 0.26));
                for k in 0..9 {
                    b.boxx(Vec3::new(0.0, 0.016, -0.22 + k as f32 * 0.055), Vec3::new(0.4, 0.005, 0.012));
                }
            });
            // the bell panel: a steel box of buttons, its conduit going up under the canopy
            b.mat(L_PAINT, M_METAL, rgb(0.36, 0.38, 0.4), 0.5);
            b.boxx(Vec3::new(-0.98, h + 1.38, 0.014), Vec3::new(0.075, 0.12, 0.014));
            b.mat(L_WHITE, M_DEFAULT, rgb(0.05, 0.05, 0.05), 0.5);
            for k in 0..8 {
                b.boxx(Vec3::new(-0.98 + if k % 2 == 0 { -0.03 } else { 0.03 }, h + 1.31 + (k / 2) as f32 * 0.048, 0.03), Vec3::new(0.014, 0.012, 0.004));
            }
            b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.4, 0.4, 0.38), 0.0);
            b.tube(&[Vec3::new(-0.98, h + 1.5, 0.012), Vec3::new(-0.98, cy - 0.06, 0.012)], &|_| 0.009, 2, false);
            // a boot scraper let into the step: a bar between two stubs
            b.mat(L_RUST, M_METAL, rgb(0.3, 0.25, 0.22), 0.0);
            b.tube(&[Vec3::new(w * 0.5 - 0.5, h - 0.01, d - 0.22), Vec3::new(w * 0.5 - 0.5, h + 0.13, d - 0.22), Vec3::new(w * 0.5 - 0.16, h + 0.13, d - 0.22), Vec3::new(w * 0.5 - 0.16, h - 0.01, d - 0.22)], &|_| 0.008, 2, false);
            // a lamp in a wire cage under the slab
            b.mat(L_WHITE, M_METAL, rgb(0.25, 0.25, 0.25), 0.5);
            b.cyl(Vec3::new(0.0, cy - 0.02, 0.35), Vec3::new(0.0, cy - 0.09, 0.35), 0.06, 0.06, 5, false, true);
            b.mat(L_WHITE, M_ROOM, room_col([1.0, 0.85, 0.55], 77), 0.5);
            b.blob(Vec3::new(0.0, cy - 0.15, 0.35), Vec3::new(0.05, 0.07, 0.05), 2, |_| 0.0);
        }
    }
}

/// A balcony (origin on the wall, at the level of its floor): a slab, a rail of steel angle with
/// sheets between the posts, and whatever the people behind it have made of it.
pub(crate) fn balcony(b: &mut MeshBuilder, w: f32, d: f32, seed: u32, lod: usize, wind: f32) {
    let hw = w * 0.5;
    b.mat(L_CRACKED, M_DEFAULT, rgb(0.66, 0.65, 0.62), 0.0);
    b.uv_scale = 0.5;
    b.uv_off = Vec2::new(hf(seed, 21) * 3.0, hf(seed, 22) * 3.0);
    b.boxx(Vec3::new(0.0, -0.07, d * 0.5), Vec3::new(hw, 0.07, d * 0.5));
    let sheet = [[0.36, 0.46, 0.56], [0.5, 0.52, 0.5], [0.62, 0.52, 0.3], [0.38, 0.5, 0.4], [0.6, 0.6, 0.57], [0.5, 0.3, 0.24]][(seed % 6) as usize];
    let rail = 1.02;
    if lod >= 2 {
        b.mat(L_PAINTED, M_DEFAULT, rgb(sheet[0], sheet[1], sheet[2]), 0.0);
        b.boxx(Vec3::new(0.0, rail * 0.5, d * 0.5), Vec3::new(hw - 0.02, rail * 0.5, d * 0.5 - 0.02));
        return;
    }
    // sheets: the front in three, one at each end
    b.mat(if seed % 4 == 3 { L_RUSTPAINT } else { L_PAINTED }, M_DEFAULT, rgb(sheet[0], sheet[1], sheet[2]), 0.0);
    b.uv_scale = 0.8;
    for k in 0..3 {
        let g = 0.86 + 0.14 * hf(seed, 30 + k);
        b.col = rgb(sheet[0] * g, sheet[1] * g, sheet[2] * g);
        b.uv_off = Vec2::new(hf(seed, 40 + k) * 3.0, hf(seed, 43 + k));
        let x = -hw + (k as f32 + 0.5) * w / 3.0;
        b.boxx(Vec3::new(x, 0.53, d - 0.035), Vec3::new(w / 6.0 - 0.012, 0.44, 0.006));
    }
    for s in [-1.0f32, 1.0] {
        b.boxx(Vec3::new(s * (hw - 0.035), 0.53, d * 0.5 - 0.02), Vec3::new(0.006, 0.44, d * 0.5 - 0.04));
    }
    b.uv_off = Vec2::ZERO;
    // the frame: posts, top rail, bottom rail
    b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.34, 0.3, 0.27), 0.0);
    b.uv_scale = 0.5;
    let bar = 0.016;
    for (x, z) in [(-hw + 0.02, d - 0.02), (hw - 0.02, d - 0.02), (-hw / 3.0, d - 0.02), (hw / 3.0, d - 0.02)] {
        b.boxx(Vec3::new(x, rail * 0.5, z), Vec3::new(bar, rail * 0.5, bar));
    }
    for y in [rail, 0.07] {
        b.boxx(Vec3::new(0.0, y, d - 0.02), Vec3::new(hw, bar, bar));
        for s in [-1.0f32, 1.0] {
            b.boxx(Vec3::new(s * (hw - 0.02), y, d * 0.5), Vec3::new(bar, bar, d * 0.5));
        }
    }
    if lod > 0 {
        return;
    }
    let what = seed % 7;
    if what == 0 || what == 4 {
        // glazed in: timber posts, a row of panes, a tin roof of its own
        b.mat(L_PAINTED, M_DEFAULT, rgb(0.62, 0.6, 0.55), 0.0);
        b.uv_scale = 1.0;
        let top = 2.28;
        for k in 0..=4 {
            let x = -hw + 0.03 + (w - 0.06) * k as f32 / 4.0;
            b.boxx(Vec3::new(x, (rail + top) * 0.5, d - 0.03), Vec3::new(0.025, (top - rail) * 0.5, 0.025));
        }
        b.boxx(Vec3::new(0.0, top, d - 0.03), Vec3::new(hw, 0.03, 0.03));
        for s in [-1.0f32, 1.0] {
            b.boxx(Vec3::new(s * (hw - 0.03), top, d * 0.5), Vec3::new(0.03, 0.03, d * 0.5));
            b.boxx(Vec3::new(s * (hw - 0.03), (rail + top) * 0.5, d * 0.45), Vec3::new(0.02, (top - rail) * 0.5, 0.02));
        }
        b.mat(L_WHITE, M_GLASS, rgb(0.1, 0.12, 0.13), 0.05);
        b.quad(Vec3::new(-hw + 0.05, rail + 0.02, d - 0.03), Vec3::new(hw - 0.05, rail + 0.02, d - 0.03), Vec3::new(hw - 0.05, top - 0.03, d - 0.03), Vec3::new(-hw + 0.05, top - 0.03, d - 0.03));
        for s in [-1.0f32, 1.0] {
            b.quad(Vec3::new(s * (hw - 0.03), rail + 0.02, 0.05), Vec3::new(s * (hw - 0.03), rail + 0.02, d - 0.05), Vec3::new(s * (hw - 0.03), top - 0.03, d - 0.05), Vec3::new(s * (hw - 0.03), top - 0.03, 0.05));
        }
        b.mat(L_PAINT, M_METAL, rgb(0.42, 0.43, 0.44), 0.55);
        b.with(translate(0.0, top + 0.05, d * 0.5) * Mat4::from_rotation_x(0.12), |b| b.boxx(Vec3::ZERO, Vec3::new(hw + 0.06, 0.008, d * 0.5 + 0.08)));
    } else if what == 1 || what == 5 {
        // washing on two lines
        b.mat(L_WHITE, M_DEFAULT, rgb(0.05, 0.05, 0.05), 0.6);
        for z in [d * 0.45, d * 0.8] {
            let line: Vec<Vec3> = (0..=6).map(|k| {
                let x = lerp(-hw + 0.03, hw - 0.03, k as f32 / 6.0);
                Vec3::new(x, 1.75 - 0.05 * (1.0 - (x / hw).powi(2)), z)
            }).collect();
            b.tube(&line, &|_| 0.004, 2, false);
        }
        for s in [-1.0f32, 1.0] {
            b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.34, 0.3, 0.27), 0.0);
            b.boxx(Vec3::new(s * (hw - 0.02), 1.4, d - 0.02), Vec3::new(bar, 0.4, bar));
        }
        for (k, z) in [d * 0.45, d * 0.8].iter().enumerate() {
            crate::town_props::washing_row(b, -hw + 0.12, hw - 0.12, &|x| 1.75 - 0.05 * (1.0 - (x / hw).powi(2)), *z, 0.62, seed * 3 + k as u32, wind, 1);
        }
    } else if what == 2 {
        // a box for geraniums on the rail, a crate and an old sledge stood on end
        b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.44, 0.36), 0.0);
        b.uv_scale = 0.8;
        b.boxx(Vec3::new(-hw * 0.3, rail + 0.07, d + 0.05), Vec3::new(hw * 0.5, 0.07, 0.08));
        b.boxx(Vec3::new(hw - 0.3, 0.2, 0.3), Vec3::new(0.22, 0.2, 0.2));
        b.mat(L_WHITE, M_DEFAULT, rgb(0.14, 0.3, 0.1), 0.8);
        for k in 0..4 {
            b.blob(Vec3::new(-hw * 0.3 + (k as f32 - 1.5) * hw * 0.24, rail + 0.2, d + 0.05), Vec3::new(0.1, 0.09, 0.08), 2, |dd| (dd.x * 9.0).sin() * 0.3);
        }
        b.mat(L_WHITE, M_DEFAULT, rgb(0.7, 0.12, 0.1), 0.7);
        for k in 0..5 {
            b.blob(Vec3::new(-hw * 0.3 + (k as f32 - 2.0) * hw * 0.2, rail + 0.27 + 0.02 * (k % 2) as f32, d + 0.08), Vec3::splat(0.03), 1, |_| 0.0);
        }
    } else if what == 3 {
        // skis, a roll of roofing felt, a basin
        b.mat(L_PLANKS, M_DEFAULT, rgb(0.55, 0.42, 0.25), 0.0);
        b.uv_scale = 1.0;
        for k in 0..2 {
            b.with(translate(-hw + 0.15 + k as f32 * 0.07, 0.0, 0.1) * Mat4::from_rotation_x(0.08), |b| b.boxx(Vec3::new(0.0, 0.95, 0.0), Vec3::new(0.035, 0.95, 0.008)));
        }
        b.mat(L_RUBBER, M_DEFAULT, rgb(0.2, 0.2, 0.21), 0.9);
        b.cyl(Vec3::new(hw - 0.25, 0.0, 0.3), Vec3::new(hw - 0.25, 0.95, 0.25), 0.11, 0.11, 6, true, true);
        b.mat(L_PAINT, M_METAL, rgb(0.5, 0.5, 0.5), 0.5);
        b.with(translate(0.1, 0.0, d * 0.55), |b| b.lathe(&[(0.0, 0.01), (0.2, 0.01), (0.27, 0.16), (0.25, 0.16), (0.19, 0.03), (0.0, 0.03)], 7, false));
    }
}

// ------------------------------------------------------------------------------------------------ roofs
/// A flat roof of roofing felt laid in strips a metre wide and tarred at the laps; p(u, v) gives the surface.
pub(crate) fn felt(b: &mut MeshBuilder, x0: f32, x1: f32, lod: usize, seed: u32, p: impl Fn(f32, f32) -> Vec3) {
    let n = if lod >= 2 { 1 } else { ((x1 - x0) / 1.0).round().max(1.0) as usize };
    for k in 0..n {
        let (u0, u1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
        let g = 0.13 + 0.07 * hf(seed, 200 + k as i32) + if hf(seed, 300 + k as i32) < 0.12 { 0.07 } else { 0.0 };
        b.mat(L_RUBBER, M_DEFAULT, rgb(g, g, g * 1.04), 0.85);
        b.uv_scale = 0.3;
        b.uv_off = Vec2::new(hf(seed, 400 + k as i32) * 3.0, 0.0);
        b.quad(p(u0, 0.0), p(u1, 0.0), p(u1, 1.0), p(u0, 1.0));
        if lod == 0 && k > 0 {
            // the lap: a line of black tar, never straight
            b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.022), 0.35);
            let w = 0.02 / (x1 - x0);
            let up = Vec3::Y * 0.004;
            b.quad(p(u0 - w, 0.0) + up, p(u0 + w * 1.5, 0.0) + up, p(u0 + w * (0.5 + 2.0 * hf(seed, 500 + k as i32)), 1.0) + up, p(u0 - w * 1.4, 1.0) + up);
        }
    }
    b.uv_off = Vec2::ZERO;
}

/// One slope of a slate roof: `origin` the middle of its eave, `eu` along the eave, `et` up the
/// slope, `len` long, `w0` half as wide at the eave and `w1` at the top. Near by the sheets are laid
/// one by one, in courses that overlap; from afar the slope is one face.
#[allow(clippy::too_many_arguments)]
pub(crate) fn slate_slope(b: &mut MeshBuilder, origin: Vec3, eu: Vec3, et: Vec3, len: f32, w0: f32, w1: f32, lod: usize, seed: u32) {
    let n = eu.cross(et).normalize();
    b.uv_scale = 0.5;
    let half_at = |t: f32| lerp(w0, w1, t / len);
    let mut piece = |b: &mut MeshBuilder, xa: f32, xb: f32, t0: f32, t1: f32, lift0: f32, lift1: f32, uoff: Vec2| {
        let (l0, r0, l1, r1) = (xa.max(-half_at(t0)), xb.min(half_at(t0)), xa.max(-half_at(t1)), xb.min(half_at(t1)));
        if r0 - l0 < 0.01 {
            return;
        }
        let (l1, r1) = if r1 < l1 { ((l1 + r1) * 0.5, (l1 + r1) * 0.5) } else { (l1, r1) };
        let p = |x: f32, t: f32, lift: f32| origin + eu * x + et * t + n * lift;
        let ids = [(l0, t0, lift0), (r0, t0, lift0), (r1, t1, lift1), (l1, t1, lift1)].map(|(x, t, lf)| b.v(p(x, t, lf), n, Vec2::new(x, t) + uoff));
        b.quad_idx(ids[0], ids[1], ids[2], ids[3]);
    };
    if lod > 0 {
        b.mat(L_SLATE, M_DEFAULT, rgb(0.86, 0.86, 0.86), 0.0);
        piece(b, -w0, w0, 0.0, len, 0.0, 0.0, Vec2::ZERO);
        return;
    }
    let courses = (len / 1.55).ceil().max(1.0) as usize;
    let cl = len / courses as f32;
    let sheets = ((2.0 * w0) / 1.13).ceil() as i32;
    for c in 0..courses {
        let (t0, t1) = (c as f32 * cl - if c > 0 { 0.14 } else { 0.0 }, (c + 1) as f32 * cl);
        let shift = hf(seed, 100 + c as i32) * 0.6;
        for s in -1..=sheets {
            let xa = -w0 + (s as f32 + shift) * 1.13;
            let hh = hash2i(s, c as i32, seed);
            // a few have slipped, a few are newer and paler, one in fifty has gone
            if h01(hh) < 0.02 && c > 0 {
                continue;
            }
            let g = 0.84 + 0.06 * h01(hh.rotate_left(7)) + if h01(hh.rotate_left(13)) < 0.04 { 0.07 } else { 0.0 };
            b.mat(L_SLATE, M_DEFAULT, rgb(g, g, g * 0.98), 0.0);
            let slip = if h01(hh.rotate_left(19)) < 0.06 { -0.12 } else { 0.0 };
            piece(b, xa + 0.004, xa + 1.126, t0 + slip, t1 + slip.min(0.0), 0.03, 0.006, Vec2::new(h01(hh) * 2.0, c as f32 * 0.7));
        }
        // the butt of the course: the thickness of the sheet, in shadow
        b.mat(L_SLATE, M_DEFAULT, rgb(0.4, 0.4, 0.4), 0.0);
        let (l, r) = (-half_at(t0), half_at(t0));
        let p = |x: f32, lift: f32| origin + eu * x + et * t0 + n * lift;
        let ids = [p(l, 0.0), p(r, 0.0), p(r, 0.03), p(l, 0.03)].map(|q| b.v(q, -et, Vec2::new(q.x, q.y)));
        b.quad_idx(ids[0], ids[1], ids[2], ids[3]);
    }
}

/// A chimney stack through the roof: brick, sooted at the top, under a concrete cap.
pub(crate) fn stack(b: &mut MeshBuilder, c: Vec3, w: f32, d: f32, h: f32, layer: u8, lod: usize) {
    b.mat(layer, M_DEFAULT, rgb(0.72, 0.68, 0.66), 0.0);
    b.uv_scale = 0.5;
    b.boxx(c + Vec3::Y * (h * 0.5 - 0.4), Vec3::new(w * 0.5, h * 0.5 + 0.4, d * 0.5));
    if lod == 0 {
        b.mat(layer, M_DEFAULT, rgb(0.4, 0.37, 0.36), 0.0);
        b.boxx(c + Vec3::Y * (h - 0.12), Vec3::new(w * 0.5 + 0.035, 0.1, d * 0.5 + 0.035));
    }
    b.mat(L_CONCRETE, M_DEFAULT, rgb(0.6, 0.6, 0.58), 0.0);
    slab(b, c + Vec3::Y * (h + 0.07), w * 0.5 + 0.07, d * 0.5 + 0.07, 0.07, 0.015);
    if lod == 0 {
        b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.95);
        b.boxx(c + Vec3::Y * (h + 0.071), Vec3::new(w * 0.5 - 0.12, 0.002, d * 0.5 - 0.12));
    }
}

/// A television aerial on a pipe mast (origin at its foot): never straight, never the same twice.
pub(crate) fn aerial(b: &mut MeshBuilder, at: Vec3, h: f32, seed: u32) {
    b.mat(L_WHITE, M_METAL, rgb(0.42, 0.43, 0.44), 0.5);
    let lean = Mat4::from_rotation_x((hf(seed, 61) - 0.5) * 0.16) * Mat4::from_rotation_z((hf(seed, 62) - 0.5) * 0.16);
    b.with(Mat4::from_translation(at) * rot_y(hf(seed, 63) * 6.28) * lean, |b| {
        b.cyl(Vec3::ZERO, Vec3::Y * h, 0.016, 0.012, 3, false, true);
        // the boom and its rods
        let boom = 0.9 + 0.5 * hf(seed, 64);
        b.cyl(Vec3::new(-boom * 0.4, h - 0.1, 0.0), Vec3::new(boom * 0.6, h - 0.1, 0.0), 0.008, 0.008, 2, false, false);
        let rods = 4 + (seed % 4) as usize;
        for k in 0..rods {
            let x = -boom * 0.4 + boom * k as f32 / (rods - 1) as f32;
            let l = 0.34 - 0.03 * k as f32;
            b.cyl(Vec3::new(x, h - 0.1, -l), Vec3::new(x, h - 0.1, l), 0.004, 0.004, 2, false, false);
        }
        if seed % 3 == 0 {
            b.cyl(Vec3::new(-0.25, h * 0.7, 0.0), Vec3::new(0.25, h * 0.7, 0.0), 0.006, 0.006, 2, false, false);
            for s in [-1.0f32, 1.0] {
                b.cyl(Vec3::new(s * 0.25, h * 0.7, -0.5), Vec3::new(s * 0.25, h * 0.7, 0.5), 0.004, 0.004, 2, false, false);
            }
        }
    });
}

/// A rain pipe down a wall in the wall's frame: from a funnel under the eaves at (x, top) to a shoe at the ground.
pub(crate) fn rain_pipe(b: &mut MeshBuilder, x: f32, top: f32, out: f32, lod: usize) {
    b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.5, 0.47, 0.42), 0.0);
    b.uv_scale = 0.6;
    let r = 0.055;
    let path = [Vec3::new(x, top + 0.05, out), Vec3::new(x, top - 0.25, out), Vec3::new(x, top - 0.75, 0.1), Vec3::new(x, 0.55, 0.1), Vec3::new(x, 0.28, 0.16), Vec3::new(x, 0.2, 0.34)];
    b.tube(&path, &|_| r, if lod == 0 { 5 } else { 3 }, false);
    if lod == 0 {
        b.with(translate(x, top + 0.02, out), |b| b.lathe(&[(r, 0.0), (0.11, 0.16), (0.115, 0.17)], 5, false));
        b.mat(L_RUST, M_METAL, rgb(0.3, 0.25, 0.22), 0.0);
        for y in [top - 1.2, top * 0.5, 1.0] {
            b.boxx(Vec3::new(x, y, 0.05), Vec3::new(0.07, 0.012, 0.06));
        }
    }
}

// ------------------------------------------------------------------------------------------------ two-storey houses
struct House {
    half: Vec3,
    wall: u8,
    tint: [u8; 4],
    uv: f32,
    trim: (u8, [u8; 4]),
    plinth: [u8; 4],
    gable: bool,
    bays: usize,
    doors: Vec<f32>,
    balc: Vec<usize>,
    frame: [u8; 4],
    surround: bool,
    seed: u32,
}

fn house(h: &House, lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    let (hx, hz, top) = (h.half.x, h.half.z, h.half.y * 2.0);
    const PL: f32 = 0.7;
    const DEPTH: f32 = 0.2;
    let fl = [PL, PL + 3.1];
    let mut room: u8 = (h.seed % 40) as u8;
    faces(&mut b, hx, hz, |b, side, w| {
        let n = if side < 2 { h.bays } else { 2 };
        let bw = 2.0 * w / n as f32;
        // what fills every opening: 0 window, 1 stair window, 2 entrance, 3 balcony door
        let mut ops: Vec<(Op, u8)> = Vec::new();
        for k in 0..n {
            let cx = -w + (k as f32 + 0.5) * bw;
            let entrance = side == 0 && h.doors.iter().any(|d| (d - cx).abs() < bw * 0.5);
            for (f, base) in fl.iter().enumerate() {
                if entrance {
                    let dx = *h.doors.iter().find(|d| (**d - cx).abs() < bw * 0.5).unwrap();
                    ops.push(if f == 0 { (op(dx, 1.3, PL, PL + 2.2), 2) } else { (op(dx, 1.0, base + 0.2, base + 1.5), 1) });
                } else if side == 0 && f == 1 && h.balc.contains(&k) {
                    ops.push((op(cx, 0.85, base + 0.04, base + 2.3), 3));
                } else if side >= 2 && f == 0 && k == 1 && h.seed % 2 == 0 {
                    // (one blind bay on the end wall)
                } else {
                    ops.push((op(cx, if side >= 2 { 1.1 } else { 1.3 }, base + 0.95, base + 2.45), 0));
                }
            }
        }
        let holes: Vec<Op> = if lod >= 2 { vec![] } else { ops.iter().map(|o| o.0).collect() };
        // plinth: a step out from the wall, damp vents into the cellar
        b.mat(L_CONCRETE, M_DEFAULT, h.plinth, 0.0);
        b.uv_scale = 0.5;
        b.uv_off = Vec2::new(side as f32 * 3.3, 0.0);
        let vents: Vec<Op> = if lod == 0 { (0..n).step_by(2).map(|k| op(-w + (k as f32 + 0.5) * bw, 0.5, 0.22, 0.48)).collect() } else { vec![] };
        b.with(translate(0.0, 0.0, 0.06), |b| {
            wall(b, -w - 0.06, w + 0.06, -0.7, PL, &vents, 0.12);
            b.quad(Vec3::new(-w - 0.06, PL, 0.0), Vec3::new(w + 0.06, PL, 0.0), Vec3::new(w + 0.06, PL + 0.03, -0.06), Vec3::new(-w - 0.06, PL + 0.03, -0.06));
            b.mat(L_WHITE, M_DEFAULT, rgb(0.015, 0.015, 0.015), 0.95);
            for v in &vents {
                b.quad(Vec3::new(v.x0, v.y0, -0.11), Vec3::new(v.x1, v.y0, -0.11), Vec3::new(v.x1, v.y1, -0.11), Vec3::new(v.x0, v.y1, -0.11));
            }
        });
        // the wall itself
        b.mat(h.wall, M_DEFAULT, h.tint, 0.0);
        b.uv_scale = h.uv;
        b.uv_off = Vec2::new(side as f32 * 5.7 + hf(h.seed, 3), hf(h.seed, side as i32 + 4));
        wall(b, -w, w, PL, top, &holes, DEPTH);
        b.uv_off = Vec2::ZERO;
        // corners, the band between the floors, the cornice under the eaves
        if lod < 2 {
            b.mat(h.trim.0, M_DEFAULT, h.trim.1, 0.0);
            b.uv_scale = 0.5;
            for s in [-1.0f32, 1.0] {
                b.boxx(Vec3::new(s * (w - 0.24), (PL + top) * 0.5, 0.0), Vec3::new(0.3, (top - PL) * 0.5, 0.045));
            }
            b.boxx(Vec3::new(0.0, fl[1] - 0.12, 0.0), Vec3::new(w + 0.02, 0.08, 0.04));
            for (k, (dy, out)) in [(0.74f32, 0.04f32), (0.62, 0.085), (0.5, 0.13)].iter().enumerate() {
                b.uv_off = Vec2::new(0.0, k as f32 * 0.3);
                b.boxx(Vec3::new(0.0, top - dy + 0.06, 0.0), Vec3::new(w + out, 0.06, *out));
            }
            b.uv_off = Vec2::ZERO;
        }
        for (i, (o, what)) in ops.iter().enumerate() {
            room = room.wrapping_add(1).max(1);
            let seed = h.seed * 131 + side as u32 * 977 + i as u32 * 53;
            let (cx, cy, ow, oh) = ((o.x0 + o.x1) * 0.5, (o.y0 + o.y1) * 0.5, o.x1 - o.x0, o.y1 - o.y0);
            match what {
                2 => {
                    b.with(translate(cx, o.y0, 0.0), |b| door(b, ow, oh, DEPTH, rgb(0.34, 0.2, 0.14), 0, lod, seed));
                    if lod < 2 {
                        b.with(translate(cx, 0.0, 0.0), |b| porch(b, 2.8, 1.5, PL - 0.02, 3, 2.5, lod));
                        // the number of the house, on blue enamel
                        b.mat(L_WHITE, M_PAINT, rgb(0.1, 0.2, 0.5), 0.3);
                        b.boxx(Vec3::new(cx + 1.0, PL + 1.9, 0.012), Vec3::new(0.17, 0.09, 0.006));
                        b.decal(decal::house((seed as usize + (cx.abs() * 3.0) as usize) % 8), Vec3::new(cx + 1.0, PL + 1.9, 0.0195), Vec3::new(0.16, 0.0, 0.0), Vec3::new(0.0, 0.08, 0.0), 0.3);
                    }
                }
                3 => {
                    let wn = Win { w: ow, h: oh, depth: DEPTH, frame: h.frame, kind: 2, sill: false };
                    b.with(translate(cx, cy, 0.0), |b| window(b, &wn, lod, room, seed));
                    b.with(translate(cx, o.y0 - 0.02, 0.0), |b| balcony(b, 2.3, 0.95, seed, lod, 90.0));
                }
                _ => {
                    let frame = if seed % 9 == 0 { rgb(0.3, 0.42, 0.55) } else if seed % 9 == 1 { rgb(0.45, 0.3, 0.2) } else { h.frame };
                    let wn = Win { w: ow, h: oh, depth: DEPTH, frame, kind: if *what == 1 { 2 } else { 0 }, sill: true };
                    b.with(translate(cx, cy, 0.0), |b| window(b, &wn, lod, room, seed));
                    if h.surround && lod < 2 {
                        // a plaster band round the opening, and a keystone
                        b.mat(L_PLASTER_BRICK, M_DEFAULT, rgb(0.9, 0.88, 0.82), 0.0);
                        b.uv_scale = 0.5;
                        let (hw, hh) = (ow * 0.5, oh * 0.5);
                        b.boxx(Vec3::new(cx, cy + hh + 0.07, 0.0), Vec3::new(hw + 0.14, 0.07, 0.03));
                        for s in [-1.0f32, 1.0] {
                            b.boxx(Vec3::new(cx + s * (hw + 0.07), cy, 0.0), Vec3::new(0.07, hh, 0.03));
                        }
                        b.boxx(Vec3::new(cx, cy + hh + 0.1, 0.0), Vec3::new(0.09, 0.12, 0.045));
                    } else if lod == 0 {
                        // a soldier course over the opening
                        b.mat(h.wall, M_DEFAULT, rgb(0.62, 0.6, 0.58), 0.0);
                        b.uv_scale = h.uv;
                        b.boxx(Vec3::new(cx, o.y1 + 0.09, 0.0), Vec3::new(ow * 0.5 + 0.12, 0.09, 0.02));
                    }
                }
            }
        }
        if lod < 2 && side < 2 {
            for s in [-1.0f32, 1.0] {
                rain_pipe(b, s * (w - 0.7), top - 0.22, 0.62, lod);
            }
        }
    });
    // ---- roof
    let over = 0.55;
    let rise = hz * 0.62;
    let slope = rise / hz;
    let (ex, ez, ey, ry) = (hx + over, hz + over, top - over * slope, top + rise);
    let len = ((ry - ey).powi(2) + ez * ez).sqrt();
    let rx = if h.gable { ex } else { hx - hz };
    slate_slope(&mut b, Vec3::new(0.0, ey, ez), Vec3::X, Vec3::new(0.0, ry - ey, -ez) / len, len, ex, rx, lod, h.seed);
    slate_slope(&mut b, Vec3::new(0.0, ey, -ez), -Vec3::X, Vec3::new(0.0, ry - ey, ez) / len, len, ex, rx, lod, h.seed + 1);
    if h.gable {
        // the gables: the wall carried up, with a vent to the loft, and boards along the verge
        for s in [-1.0f32, 1.0] {
            b.mat(h.wall, M_DEFAULT, h.tint, 0.0);
            b.uv_scale = h.uv;
            let n = Vec3::X * s;
            let ids = [Vec3::new(s * hx, top, hz), Vec3::new(s * hx, top, -hz), Vec3::new(s * hx, ry - 0.02, 0.0)].map(|p| b.v(p, n, Vec2::new(p.z, p.y)));
            b.tri(ids[0], ids[1], ids[2]);
            if lod < 2 {
                b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.9);
                b.boxx(Vec3::new(s * (hx + 0.005), top + rise * 0.42, 0.0), Vec3::new(0.01, 0.3, 0.3));
                b.mat(L_PAINTED, M_DEFAULT, h.frame, 0.0);
                b.uv_scale = 1.0;
                for k in 0..4 {
                    b.boxx(Vec3::new(s * (hx + 0.02), top + rise * 0.42 - 0.24 + k as f32 * 0.16, 0.0), Vec3::new(0.012, 0.03, 0.32));
                }
                for sz in [-1.0f32, 1.0] {
                    let (a, c) = (Vec3::new(s * (ex - 0.02), ey - 0.04, sz * ez), Vec3::new(s * (ex - 0.02), ry - 0.04, 0.0));
                    let ang = (c.y - a.y).atan2((c.z - a.z).abs());
                    b.with(Mat4::from_translation((a + c) * 0.5) * Mat4::from_rotation_x(sz * ang), |b| b.boxx(Vec3::ZERO, Vec3::new(0.02, 0.09, (c - a).length() * 0.5)));
                }
            }
        }
    } else {
        for (s, eu) in [(1.0f32, -Vec3::Z), (-1.0, Vec3::Z)] {
            slate_slope(&mut b, Vec3::new(s * ex, ey, 0.0), eu, Vec3::new(-s * ez, ry - ey, 0.0) / len, len, ez, 0.0, lod, h.seed + 2);
        }
    }
    // soffit and fascia all round, ridge and hips capped with half-round pieces
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.47, 0.42), 0.0);
    b.uv_scale = 0.5;
    let sy = ey - 0.03;
    b.quad(Vec3::new(-ex, sy, hz), Vec3::new(ex, sy, hz), Vec3::new(ex, sy, ez), Vec3::new(-ex, sy, ez));
    b.quad(Vec3::new(-ex, sy, -ez), Vec3::new(ex, sy, -ez), Vec3::new(ex, sy, -hz), Vec3::new(-ex, sy, -hz));
    b.quad(Vec3::new(hx, sy, -hz), Vec3::new(ex, sy, -hz), Vec3::new(ex, sy, hz), Vec3::new(hx, sy, hz));
    b.quad(Vec3::new(-ex, sy, -hz), Vec3::new(-hx, sy, -hz), Vec3::new(-hx, sy, hz), Vec3::new(-ex, sy, hz));
    if lod < 2 {
        b.mat(L_PAINTED, M_DEFAULT, rgb(0.42, 0.38, 0.33), 0.0);
        b.uv_scale = 1.0;
        for s in [-1.0f32, 1.0] {
            b.boxx(Vec3::new(0.0, ey - 0.06, s * (ez - 0.02)), Vec3::new(ex, 0.08, 0.02));
            if !h.gable {
                b.boxx(Vec3::new(s * (ex - 0.02), ey - 0.06, 0.0), Vec3::new(0.02, 0.08, ez));
            }
        }
        b.mat(L_SLATE, M_DEFAULT, rgb(0.7, 0.7, 0.7), 0.0);
        b.uv_scale = 0.5;
        b.cyl(Vec3::new(-rx, ry + 0.03, 0.0), Vec3::new(rx, ry + 0.03, 0.0), 0.07, 0.07, 4, true, true);
        if !h.gable {
            for sx in [-1.0f32, 1.0] {
                for sz in [-1.0f32, 1.0] {
                    b.cyl(Vec3::new(sx * rx, ry + 0.03, 0.0), Vec3::new(sx * ex, ey + 0.05, sz * ez), 0.06, 0.06, 4, false, true);
                }
            }
        }
        // gutters along the long eaves
        b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.5, 0.47, 0.42), 0.0);
        for s in [-1.0f32, 1.0] {
            b.cyl(Vec3::new(-ex + 0.05, ey - 0.05, s * (ez + 0.06)), Vec3::new(ex - 0.05, ey - 0.1, s * (ez + 0.06)), 0.065, 0.065, 3, true, true);
        }
    }
    // stacks, a dormer vent, aerials
    let nst = if lod < 2 { 3 } else { 2 };
    for k in 0..nst {
        let x = -rx * 0.75 + 1.5 * rx * (k as f32 + 0.5) / nst as f32 + (hf(h.seed, 70 + k as i32) - 0.5);
        stack(&mut b, Vec3::new(x, ry - 0.5, if k % 2 == 0 { 0.55 } else { -0.55 }), 0.75, 0.6, 1.5, L_BRICK_RED, lod);
    }
    if lod == 0 {
        for k in 0..3 {
            let x = -rx * 0.8 + 1.6 * rx * hf(h.seed, 80 + k);
            aerial(&mut b, Vec3::new(x, ry - 0.1, if k % 2 == 0 { -0.25 } else { 0.25 }), 1.8 + 1.4 * hf(h.seed, 84 + k), h.seed * 7 + k as u32);
        }
        // a dormer on the front slope: a little gabled box with a louvre
        let t = 0.45;
        let c = Vec3::new(hx * 0.2, lerp(ey, ry, t), lerp(ez, 0.0, t));
        b.mat(L_PAINTED, M_DEFAULT, rgb(0.44, 0.4, 0.35), 0.0);
        b.uv_scale = 1.0;
        b.boxx(c + Vec3::new(0.0, 0.3, 0.55), Vec3::new(0.5, 0.42, 0.6));
        b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.9);
        b.boxx(c + Vec3::new(0.0, 0.34, 1.152), Vec3::new(0.36, 0.26, 0.004));
        b.mat(L_SLATE, M_DEFAULT, rgb(0.8, 0.8, 0.8), 0.0);
        b.uv_scale = 0.5;
        for s in [-1.0f32, 1.0] {
            b.with(Mat4::from_translation(c + Vec3::new(s * 0.3, 0.86, 0.45)) * Mat4::from_rotation_z(-s * 0.55), |b| b.boxx(Vec3::ZERO, Vec3::new(0.38, 0.012, 0.8)));
        }
    }
    desc(b)
}

fn house_spec(id: u8) -> House {
    match id {
        T_HOUSE_A => House { half: HOUSE_A_HALF, wall: L_BRICK_RED, tint: rgb(0.92, 0.9, 0.88), uv: 0.5, trim: (L_BRICK_RED, rgb(0.72, 0.68, 0.66)), plinth: rgb(0.5, 0.5, 0.48), gable: false, bays: 7, doors: vec![0.0], balc: vec![1, 5], frame: rgb(0.86, 0.85, 0.8), surround: false, seed: 11 },
        T_HOUSE_B => House { half: HOUSE_B_HALF, wall: L_PLASTER, tint: rgb(0.95, 0.93, 0.86), uv: 1.0 / 3.4, trim: (L_PLASTER_BRICK, rgb(0.92, 0.9, 0.84)), plinth: rgb(0.42, 0.4, 0.38), gable: true, bays: 8, doors: vec![-6.3, 6.3], balc: vec![], frame: rgb(0.84, 0.84, 0.8), surround: true, seed: 23 },
        _ => House { half: HOUSE_C_HALF, wall: L_BRICK, tint: rgb(1.0, 0.98, 0.94), uv: 0.5, trim: (L_BRICK_RED, rgb(0.8, 0.74, 0.7)), plinth: rgb(0.46, 0.45, 0.43), gable: true, bays: 6, doors: vec![0.0], balc: vec![1, 4], frame: rgb(0.4, 0.5, 0.56), surround: false, seed: 37 },
    }
}

// ------------------------------------------------------------------------------------------------ the five-storey panel block
fn khrushchyovka(lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    let (hx, hz) = (KHR_HALF.x, KHR_HALF.z);
    const PL: f32 = 0.9;
    const FH: f32 = 2.8;
    const DEPTH: f32 = 0.16;
    let top = PL + 5.0 * FH;
    let roof = KHR_HALF.y * 2.0;
    let white = rgb(0.84, 0.84, 0.8);
    let mut room: u8 = 0;
    faces(&mut b, hx, hz, |b, side, w| {
        let n = if side < 2 { 15 } else { 3 };
        let bw = 2.0 * w / n as f32;
        // the sealant in the joints, seen between the panels
        if lod < 2 {
            b.mat(L_WHITE, M_DEFAULT, rgb(0.07, 0.07, 0.07), 0.9);
            for k in 0..=n {
                let x = -w + k as f32 * bw;
                b.quad(Vec3::new(x - 0.03, PL, -0.018), Vec3::new(x + 0.03, PL, -0.018), Vec3::new(x + 0.03, top, -0.018), Vec3::new(x - 0.03, top, -0.018));
            }
            for f in 0..=5 {
                let y = PL + f as f32 * FH;
                b.quad(Vec3::new(-w, y - 0.03, -0.018), Vec3::new(w, y - 0.03, -0.018), Vec3::new(w, y + 0.03, -0.018), Vec3::new(-w, y + 0.03, -0.018));
            }
        }
        // plinth with cellar lights
        b.mat(L_CONCRETE, M_DEFAULT, rgb(0.46, 0.46, 0.44), 0.0);
        b.uv_scale = 0.5;
        let vents: Vec<Op> = if lod == 0 { (0..n).map(|k| op(-w + (k as f32 + 0.5) * bw, 0.6, 0.35, 0.65)).collect() } else { vec![] };
        b.with(translate(0.0, 0.0, 0.05), |b| {
            wall(b, -w - 0.05, w + 0.05, -0.8, PL, &vents, 0.12);
            b.quad(Vec3::new(-w - 0.05, PL, 0.0), Vec3::new(w + 0.05, PL, 0.0), Vec3::new(w + 0.05, PL + 0.03, -0.05), Vec3::new(-w - 0.05, PL + 0.03, -0.05));
            b.mat(L_WHITE, M_DEFAULT, rgb(0.015, 0.015, 0.015), 0.95);
            for v in &vents {
                b.quad(Vec3::new(v.x0, v.y0, -0.11), Vec3::new(v.x1, v.y0, -0.11), Vec3::new(v.x1, v.y1, -0.11), Vec3::new(v.x0, v.y1, -0.11));
            }
        });
        for k in 0..n {
            let (x0, x1) = (-w + k as f32 * bw, -w + (k + 1) as f32 * bw);
            let cx = (x0 + x1) * 0.5;
            let sec = k % 5;
            for f in 0..5usize {
                let base = PL + f as f32 * FH;
                let seed = side as u32 * 7001 + k as u32 * 131 + f as u32 * 17;
                room = room.wrapping_add(1).max(1);
                // what this panel holds: (opening, kind) - 0 window, 1 stair light, 2 entrance, 3 balcony door
                let mut ops: Vec<(Op, u8, u8)> = Vec::new();
                let mut balc = false;
                if side == 0 {
                    if sec == 2 {
                        // the stair lights are not at the height of the rooms' windows
                        if f == 0 {
                            ops.push((op(cx, 1.4, PL, PL + 2.1), 2, 0));
                        } else {
                            ops.push((op(cx, 1.5, base + 1.25, base + 2.2), 1, 2));
                        }
                    } else {
                        ops.push((op(cx, if sec == 0 || sec == 4 { 1.8 } else { 1.3 }, base + 0.9, base + 2.35), 0, if sec == 0 || sec == 4 { 1 } else { 0 }));
                    }
                } else if side == 1 {
                    if (sec == 1 || sec == 3) && f > 0 {
                        ops.push((Op { x0: cx - 1.05, x1: cx - 0.3, y0: base + 0.04, y1: base + 2.35 }, 3, 2));
                        ops.push((Op { x0: cx - 0.3, x1: cx + 0.95, y0: base + 0.9, y1: base + 2.35 }, 0, 0));
                        balc = true;
                    } else {
                        ops.push((op(cx, 1.8, base + 0.9, base + 2.35), 0, 1));
                    }
                } else if k == 1 && side == 2 {
                    ops.push((op(cx, 1.3, base + 0.9, base + 2.35), 0, 0));
                }
                let holes: Vec<Op> = if lod >= 2 { vec![] } else { ops.iter().map(|o| o.0).collect() };
                // the panel: pebble-dash concrete, each cast a little differently, some painted over since
                let hh = hash2i(k as i32 + side as i32 * 40, f as i32, 5501);
                let g = 0.8 + 0.2 * h01(hh);
                let c = if h01(hh.rotate_left(9)) < 0.1 { [g * 1.0, g * 0.93, g * 0.8] } else if h01(hh.rotate_left(9)) < 0.18 { [g * 0.86, g * 0.92, g * 0.95] } else { [g, g * 0.99, g * 0.96] };
                b.mat(L_PANEL, M_DEFAULT, rgb(c[0], c[1], c[2]), 0.0);
                b.uv_scale = 1.0 / 2.6;
                b.uv_off = Vec2::new(h01(hh.rotate_left(3)) * 5.0, h01(hh.rotate_left(17)) * 5.0);
                let gap = if lod < 2 { 0.013 } else { 0.0 };
                let (px0, px1, py0, py1) = (x0 + gap, x1 - gap, base + gap, base + FH - gap);
                wall(b, px0, px1, py0, py1, &holes, DEPTH);
                if lod == 0 {
                    // the thickness of the panel at its joints
                    b.quad(Vec3::new(px0, py0, -0.02), Vec3::new(px0, py0, 0.0), Vec3::new(px0, py1, 0.0), Vec3::new(px0, py1, -0.02));
                    b.quad(Vec3::new(px1, py0, 0.0), Vec3::new(px1, py0, -0.02), Vec3::new(px1, py1, -0.02), Vec3::new(px1, py1, 0.0));
                    b.quad(Vec3::new(px0, py1, 0.0), Vec3::new(px1, py1, 0.0), Vec3::new(px1, py1, -0.02), Vec3::new(px0, py1, -0.02));
                    b.quad(Vec3::new(px0, py0, -0.02), Vec3::new(px1, py0, -0.02), Vec3::new(px1, py0, 0.0), Vec3::new(px0, py0, 0.0));
                }
                b.uv_off = Vec2::ZERO;
                for (i, (o, what, kind)) in ops.iter().enumerate() {
                    let seed = seed * 3 + i as u32;
                    let (ox, oy, ow, oh) = ((o.x0 + o.x1) * 0.5, (o.y0 + o.y1) * 0.5, o.x1 - o.x0, o.y1 - o.y0);
                    if *what == 2 {
                        b.with(translate(ox, o.y0, 0.0), |b| door(b, ow, oh, DEPTH, rgb(0.33, 0.21, 0.15), 0, lod, seed));
                    } else {
                        let frame = if seed % 11 == 0 { rgb(0.32, 0.44, 0.56) } else if seed % 11 == 1 { rgb(0.5, 0.36, 0.24) } else { white };
                        let wn = Win { w: ow, h: oh, depth: DEPTH, frame, kind: *kind, sill: *what == 0 };
                        b.with(translate(ox, oy, 0.0), |b| window(b, &wn, lod, room, seed));
                    }
                }
                if balc {
                    b.with(translate(cx, base + 0.02, 0.0), |b| balcony(b, 2.9, 1.0, seed * 5 + 1, lod, if f <= 1 { 90.0 } else { 0.0 }));
                }
            }
            // entrances: a porch under a slab, the door set back in the stair bay
            if side == 0 && sec == 2 && lod < 2 {
                b.with(translate(cx, 0.0, 0.0), |b| porch(b, 3.2, 2.2, PL - 0.03, 3, 2.35, lod));
            }
        }
        // the parapet: a band of plain panel, tin on top
        b.mat(L_PANEL, M_DEFAULT, rgb(0.74, 0.73, 0.7), 0.0);
        b.uv_scale = 1.0 / 2.6;
        wall(b, -w, w, top, roof, &[], 0.0);
        if lod < 2 {
            b.mat(L_PAINT, M_METAL, rgb(0.44, 0.45, 0.46), 0.5);
            b.boxx(Vec3::new(0.0, roof + 0.012, -0.1), Vec3::new(w + 0.03, 0.012, 0.15));
        }
        // the gas main along the street front: yellow once
        if side == 1 && lod < 2 {
            b.mat(L_PAINT, M_PAINT, rgb(0.62, 0.52, 0.14), 0.5);
            b.uv_scale = 0.6;
            let y = PL + 2.55;
            b.tube(&[Vec3::new(-w + 0.6, -0.3, 0.12), Vec3::new(-w + 0.6, y - 0.1, 0.12), Vec3::new(-w + 0.7, y, 0.12), Vec3::new(w - 0.5, y, 0.12)], &|_| 0.028, 3, true);
            if lod == 0 {
                for k in 0..n {
                    if k % 5 == 1 || k % 5 == 3 {
                        let x = -w + (k as f32 + 0.5) * bw + 1.25;
                        b.tube(&[Vec3::new(x, y, 0.12), Vec3::new(x, y + 0.2, 0.1), Vec3::new(x, top - 1.2, 0.1)], &|_| 0.016, 3, false);
                    }
                }
            }
        }
    });
    // ---- the roof: felt and tar, vent shafts, the booths over the stairs, a forest of aerials
    let ry = roof - 0.35;
    felt(&mut b, -hx, hx, lod, 71, |u, v| Vec3::new(lerp(-hx, hx, u), ry, lerp(hz, -hz, v)));
    b.mat(L_PANEL, M_DEFAULT, rgb(0.6, 0.6, 0.58), 0.0);
    b.uv_scale = 1.0 / 2.6;
    // (the inside of the parapet)
    for (a, c) in [(Vec3::new(-hx + 0.25, ry, hz - 0.25), Vec3::new(hx - 0.25, ry, hz - 0.25)), (Vec3::new(hx - 0.25, ry, -hz + 0.25), Vec3::new(-hx + 0.25, ry, -hz + 0.25)), (Vec3::new(hx - 0.25, ry, hz - 0.25), Vec3::new(hx - 0.25, ry, -hz + 0.25)), (Vec3::new(-hx + 0.25, ry, -hz + 0.25), Vec3::new(-hx + 0.25, ry, hz - 0.25))] {
        b.quad(a, c, c + Vec3::Y * 0.36, a + Vec3::Y * 0.36);
    }
    for sec in 0..3 {
        let sx = -16.0 + sec as f32 * 16.0;
        if lod < 2 {
            b.mat(L_BRICK, M_DEFAULT, rgb(0.9, 0.88, 0.84), 0.0);
            b.uv_scale = 0.5;
            b.boxx(Vec3::new(sx, ry + 1.05, 2.4), Vec3::new(1.5, 1.05, 1.6));
            b.mat(L_CONCRETE, M_DEFAULT, rgb(0.6, 0.6, 0.58), 0.0);
            slab(&mut b, Vec3::new(sx, ry + 2.2, 2.4), 1.7, 1.8, 0.12, 0.02);
            b.with(translate(sx - 1.5, ry, 2.4) * rot_y(-FRAC_PI_2), |b| door(b, 0.8, 1.7, -0.02, rgb(0.5, 0.48, 0.44), 2, lod.max(1), sec as u32));
        }
        for (k, dx) in [-5.5f32, 5.5].iter().enumerate() {
            stack(&mut b, Vec3::new(sx + dx, ry, -0.6), 1.3, 0.7, 1.1, L_BRICK, lod);
            if lod == 0 {
                aerial(&mut b, Vec3::new(sx + dx + 0.9, ry, -0.6), 2.2 + hf(sec as u32 * 2 + k as u32, 90), sec as u32 * 31 + k as u32);
            }
        }
        if lod == 0 {
            for k in 0..3 {
                let s = sec as u32 * 13 + k as u32 + 400;
                aerial(&mut b, Vec3::new(sx - 6.5 + 13.0 * hf(s, 91), ry, -4.5 + 9.0 * hf(s, 92)), 1.6 + 1.6 * hf(s, 93), s);
            }
            // puddles of old tar, and a strip of patched felt
            b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.035), 0.3);
            for k in 0..3 {
                let s = sec as u32 * 17 + k as u32 + 800;
                b.with(translate(sx - 6.0 + 12.0 * hf(s, 94), ry + 0.004, -4.0 + 8.0 * hf(s, 95)) * rot_y(hf(s, 96) * 3.0), |b| b.quad(Vec3::new(-1.6, 0.0, 0.5), Vec3::new(1.6, 0.0, 0.5), Vec3::new(1.4, 0.0, -0.6), Vec3::new(-1.2, 0.0, -0.4)));
            }
        }
    }
    desc(b)
}

// ------------------------------------------------------------------------------------------------ the shop
/// Block letters cut from board, standing off a sign (origin: bottom left of the line of text).
pub(crate) fn letters(b: &mut MeshBuilder, text: &str, h: f32, thick: f32) -> f32 {
    let w = h * 0.62;
    let mut x = 0.0;
    for ch in text.chars() {
        let strokes: &[&[(f32, f32)]] = match ch {
            'П' => &[&[(0.0, 0.0), (0.0, 1.0), (1.0, 1.0), (1.0, 0.0)]],
            'Р' => &[&[(0.0, 0.0), (0.0, 1.0), (0.8, 1.0), (1.0, 0.85), (1.0, 0.62), (0.8, 0.48), (0.0, 0.48)]],
            'О' | '0' => &[&[(0.2, 0.0), (0.0, 0.2), (0.0, 0.8), (0.2, 1.0), (0.8, 1.0), (1.0, 0.8), (1.0, 0.2), (0.8, 0.0), (0.2, 0.0)]],
            'Д' => &[&[(0.0, -0.16), (0.0, 0.0), (1.0, 0.0), (1.0, -0.16)], &[(0.14, 0.0), (0.3, 1.0), (0.86, 1.0), (0.86, 0.0)]],
            'У' => &[&[(0.0, 1.0), (0.52, 0.38)], &[(1.0, 1.0), (0.36, 0.0), (0.1, 0.0)]],
            'К' => &[&[(0.0, 0.0), (0.0, 1.0)], &[(1.0, 1.0), (0.0, 0.5), (1.0, 0.0)]],
            'Т' => &[&[(0.0, 1.0), (1.0, 1.0)], &[(0.5, 1.0), (0.5, 0.0)]],
            'Ы' => &[&[(0.0, 1.0), (0.0, 0.0), (0.45, 0.0), (0.62, 0.14), (0.62, 0.4), (0.45, 0.54), (0.0, 0.54)], &[(1.0, 1.0), (1.0, 0.0)]],
            'С' => &[&[(1.0, 0.8), (0.8, 1.0), (0.2, 1.0), (0.0, 0.8), (0.0, 0.2), (0.2, 0.0), (0.8, 0.0), (1.0, 0.2)]],
            'Н' => &[&[(0.0, 0.0), (0.0, 1.0)], &[(1.0, 0.0), (1.0, 1.0)], &[(0.0, 0.5), (1.0, 0.5)]],
            'В' => &[&[(0.0, 0.0), (0.0, 1.0), (0.72, 1.0), (0.9, 0.87), (0.9, 0.66), (0.72, 0.53), (0.0, 0.53)], &[(0.72, 0.53), (1.0, 0.38), (1.0, 0.14), (0.8, 0.0), (0.0, 0.0)]],
            'А' => &[&[(0.0, 0.0), (0.5, 1.0), (1.0, 0.0)], &[(0.2, 0.4), (0.8, 0.4)]],
            'Л' => &[&[(0.0, 0.0), (0.12, 0.1), (0.3, 1.0), (1.0, 1.0), (1.0, 0.0)]],
            'Е' => &[&[(1.0, 0.0), (0.0, 0.0), (0.0, 1.0), (1.0, 1.0)], &[(0.0, 0.52), (0.8, 0.52)]],
            'Б' => &[&[(0.95, 1.0), (0.0, 1.0), (0.0, 0.0), (0.75, 0.0), (1.0, 0.16), (1.0, 0.4), (0.75, 0.56), (0.0, 0.56)]],
            'Х' => &[&[(0.0, 0.0), (1.0, 1.0)], &[(0.0, 1.0), (1.0, 0.0)]],
            '4' => &[&[(0.78, 0.0), (0.78, 1.0), (0.0, 0.32), (1.0, 0.32)]],
            _ => &[],
        };
        for s in strokes {
            for seg in s.windows(2) {
                let (p, q) = (Vec2::new(x + seg[0].0 * w, seg[0].1 * h), Vec2::new(x + seg[1].0 * w, seg[1].1 * h));
                let ang = (q.y - p.y).atan2(q.x - p.x);
                b.with(translate((p.x + q.x) * 0.5, (p.y + q.y) * 0.5, 0.0) * Mat4::from_rotation_z(ang), |b| b.boxx(Vec3::ZERO, Vec3::new((q - p).length() * 0.5 + h * 0.055, h * 0.07, thick)));
            }
        }
        x += w + h * 0.3;
    }
    x - h * 0.3
}

fn shop(lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    let (hx, hz, top) = (SHOP_HALF.x, SHOP_HALF.z, SHOP_HALF.y * 2.0);
    const PL: f32 = 0.5;
    const DEPTH: f32 = 0.22;
    let steel = rgb(0.4, 0.46, 0.5);
    let mut room: u8 = 100;
    faces(&mut b, hx, hz, |b, side, w| {
        // front: two shop windows and the door between them; a window and a door at the back; one small window each end
        let ops: Vec<(Op, u8)> = match side {
            0 => vec![(op(-4.1, 2.7, PL + 0.75, PL + 2.75), 0), (op(-1.2, 1.5, PL, PL + 2.25), 1), (op(2.9, 4.4, PL + 0.75, PL + 2.75), 0)],
            1 => vec![(op(-3.4, 1.9, PL, PL + 2.2), 2), (op(1.0, 1.2, PL + 1.5, PL + 2.5), 3), (op(4.2, 1.2, PL + 1.5, PL + 2.5), 3)],
            2 => vec![(op(0.5, 1.2, PL + 1.5, PL + 2.5), 3)],
            _ => vec![(op(-1.2, 0.95, PL, PL + 2.0), 4)],
        };
        let holes: Vec<Op> = if lod >= 2 { vec![] } else { ops.iter().map(|o| o.0).collect() };
        b.mat(L_CONCRETE, M_DEFAULT, rgb(0.4, 0.4, 0.38), 0.0);
        b.uv_scale = 0.5;
        b.with(translate(0.0, 0.0, 0.05), |b| {
            wall(b, -w - 0.05, w + 0.05, -0.7, PL, &[], 0.0);
            b.quad(Vec3::new(-w - 0.05, PL, 0.0), Vec3::new(w + 0.05, PL, 0.0), Vec3::new(w + 0.05, PL + 0.03, -0.05), Vec3::new(-w - 0.05, PL + 0.03, -0.05));
        });
        // whitewash over brick, fallen away in patches; the front is carried up as a parapet
        let wt = top + if side == 0 { 0.75 } else { 0.25 };
        b.mat(L_PLASTER_BRICK, M_DEFAULT, rgb(0.95, 0.94, 0.9), 0.0);
        b.uv_scale = 1.0 / 1.85;
        b.uv_off = Vec2::new(side as f32 * 2.3, 0.3);
        wall(b, -w, w, PL, wt, &holes, DEPTH);
        b.uv_off = Vec2::ZERO;
        if lod < 2 {
            // a dado of oil paint, the height of a hand
            b.mat(L_PAINTED, M_DEFAULT, rgb(0.3, 0.42, 0.44), 0.0);
            b.uv_scale = 0.7;
            b.with(translate(0.0, 0.0, 0.006), |b| wall(b, -w, w, PL, PL + 0.75, &holes, 0.0));
            // pilasters at the corners and a coping on the wall
            b.mat(L_PLASTER_BRICK, M_DEFAULT, rgb(0.8, 0.79, 0.75), 0.0);
            b.uv_scale = 1.0 / 1.85;
            for s in [-1.0f32, 1.0] {
                b.boxx(Vec3::new(s * (w - 0.22), (PL + wt) * 0.5, 0.0), Vec3::new(0.28, (wt - PL) * 0.5, 0.04));
            }
            b.mat(L_CONCRETE, M_DEFAULT, rgb(0.6, 0.6, 0.58), 0.0);
            b.boxx(Vec3::new(0.0, wt + 0.04, -0.12), Vec3::new(w + 0.06, 0.04, 0.2));
        }
        for (i, (o, what)) in ops.iter().enumerate() {
            room = room.wrapping_add(1);
            let seed = 9000 + side as u32 * 97 + i as u32 * 13;
            let (cx, cy, ow, oh) = ((o.x0 + o.x1) * 0.5, (o.y0 + o.y1) * 0.5, o.x1 - o.x0, o.y1 - o.y0);
            match what {
                0 | 3 => {
                    let wn = Win { w: ow, h: oh, depth: DEPTH, frame: steel, kind: 3, sill: true };
                    b.with(translate(cx, cy, 0.0), |b| window(b, &wn, lod, room, seed * 6 + 3));
                    if lod == 0 {
                        // bars: a sunburst from the corner, as every shop had
                        b.mat(L_RUST, M_METAL, rgb(0.34, 0.28, 0.24), 0.0);
                        let (hw, hh) = (ow * 0.5, oh * 0.5);
                        let nb = if *what == 0 { 9 } else { 5 };
                        for k in 0..=nb {
                            let a = k as f32 / nb as f32 * FRAC_PI_2;
                            let (dx, dy) = (a.cos(), a.sin());
                            let t = (ow / dx.max(1e-3)).min(oh / dy.max(1e-3));
                            b.cyl(Vec3::new(cx - hw, cy - hh, -0.06), Vec3::new(cx - hw + dx * t, cy - hh + dy * t, -0.06), 0.007, 0.007, 2, false, false);
                        }
                        for r in [0.35f32, 0.7] {
                            let arc: Vec<Vec3> = (0..=8).map(|k| {
                                let a = k as f32 / 8.0 * FRAC_PI_2;
                                Vec3::new(cx - hw + (a.cos() * r * oh).min(ow), cy - hh + a.sin() * r * oh, -0.06)
                            }).collect();
                            b.tube(&arc, &|_| 0.007, 2, false);
                        }
                    }
                }
                1 => b.with(translate(cx, o.y0, 0.0), |b| door(b, ow, oh, DEPTH, rgb(0.3, 0.4, 0.42), 0, lod, seed)),
                2 => b.with(translate(cx, o.y0, 0.0), |b| door(b, ow, oh, DEPTH, rgb(0.5, 0.5, 0.48), 1, lod, seed)),
                _ => b.with(translate(cx, o.y0, 0.0), |b| door(b, ow, oh, DEPTH, rgb(0.46, 0.4, 0.36), 2, lod, seed)),
            }
        }
        if side == 0 && lod < 2 {
            // the porch: a long platform with steps at the door and a ramp for the barrows at its end
            b.mat(L_CRACKED, M_DEFAULT, rgb(0.7, 0.69, 0.66), 0.0);
            b.uv_scale = 0.5;
            slab(b, Vec3::new(-1.2, PL - 0.02, 0.95), 3.2, 0.95, PL + 0.5, 0.02);
            for k in 0..2 {
                slab(b, Vec3::new(-1.2, (PL - 0.02) * (2 - k) as f32 / 3.0, 2.05 + k as f32 * 0.3), 1.5, 0.16, 0.8, 0.018);
            }
            b.with(translate(2.0, 0.0, 0.95) * Mat4::from_rotation_z(-((PL - 0.02) / 2.6).atan()), |b| slab(b, Vec3::new(1.3, PL - 0.02, 0.0), 1.32, 0.9, 0.5, 0.015));
            b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.45, 0.42, 0.38), 0.0);
            b.tube(&[Vec3::new(2.0, PL, 1.82), Vec3::new(2.0, PL + 0.85, 1.82), Vec3::new(4.5, 0.9, 1.82), Vec3::new(4.5, 0.0, 1.82)], &|_| 0.022, 3, false);
            b.tube(&[Vec3::new(-4.3, PL, 1.82), Vec3::new(-4.3, PL + 0.85, 1.82), Vec3::new(-2.8, PL + 0.85, 1.82), Vec3::new(-2.8, PL, 1.82)], &|_| 0.022, 3, false);
            // the canopy: corrugated sheet on brackets of angle iron, sagging at one end
            let cy = PL + 2.95;
            b.with(translate(0.3, cy, 0.0) * Mat4::from_rotation_z(-0.012) * Mat4::from_rotation_x(0.13), |b| {
                b.mat(L_ROOF, M_DEFAULT, rgb(0.7, 0.72, 0.74), 0.0);
                b.uv_scale = 0.6;
                b.boxx(Vec3::new(0.0, 0.0, 0.85), Vec3::new(5.9, 0.012, 0.9));
                b.mat(L_RUST, M_DEFAULT, rgb(0.4, 0.34, 0.3), 0.0);
                b.boxx(Vec3::new(0.0, -0.03, 1.72), Vec3::new(5.9, 0.025, 0.02));
                for k in 0..6 {
                    let x = -5.5 + k as f32 * 2.2;
                    b.boxx(Vec3::new(x, -0.03, 0.85), Vec3::new(0.02, 0.022, 0.88));
                    b.tube(&[Vec3::new(x, -0.05, 1.6), Vec3::new(x, -0.85, 0.03)], &|_| 0.016, 2, false);
                }
            });
            // the sign: board on a frame over the parapet, letters that were red
            b.mat(L_PAINTED, M_DEFAULT, rgb(0.74, 0.72, 0.62), 0.0);
            b.uv_scale = 0.6;
            b.boxx(Vec3::new(0.3, wt + 0.55, 0.06), Vec3::new(3.5, 0.48, 0.025));
            b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.4, 0.36, 0.32), 0.0);
            for x in [-2.9f32, 0.3, 3.5] {
                b.boxx(Vec3::new(x, wt + 0.3, -0.02), Vec3::new(0.025, 0.75, 0.025));
            }
            b.mat(L_PAINTED, M_DEFAULT, rgb(0.5, 0.16, 0.12), 0.0);
            b.uv_scale = 1.3;
            b.with(translate(-1.82, wt + 0.25, 0.09), |b| {
                letters(b, "ПРОДУКТЫ", 0.6, 0.012);
            });
        }
    });
    // flat roof behind the parapet: felt, a tin flue, a vent
    felt(&mut b, -hx, hx, lod, 72, |u, v| Vec3::new(lerp(-hx, hx, u), top + 0.02, lerp(hz, -hz, v)));
    if lod < 2 {
        b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.5, 0.46, 0.42), 0.0);
        b.uv_scale = 0.5;
        b.cyl(Vec3::new(3.6, top, -2.2), Vec3::new(3.6, top + 1.7, -2.2), 0.11, 0.11, 5, false, false);
        b.with(translate(3.6, top + 1.7, -2.2), |b| b.lathe(&[(0.24, -0.08), (0.0, 0.1)], 5, false));
        stack(&mut b, Vec3::new(-3.5, top, -1.0), 0.9, 0.6, 0.9, L_BRICK, lod);
    }
    desc(b)
}

// ------------------------------------------------------------------------------------------------ garages
fn garage(variant: usize, lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    let (hx, hz, top) = (GARAGE_HALF.x, GARAGE_HALF.z, GARAGE_HALF.y * 2.0 + [0.0, 0.15, -0.1][variant]);
    let (layer, tint, uv) = [(L_BRICK_PATCH, rgb(0.9, 0.88, 0.85), 1.0 / 1.5), (L_BRICK, rgb(1.0, 0.98, 0.95), 0.5), (L_RUSTPAINT, rgb(0.5, 0.55, 0.5), 0.4)][variant];
    let door_col = [rgb(0.3, 0.42, 0.34), rgb(0.5, 0.36, 0.28), rgb(0.34, 0.42, 0.52)][variant];
    faces(&mut b, hx, hz, |b, side, w| {
        b.mat(layer, M_DEFAULT, tint, 0.0);
        b.uv_scale = uv;
        b.uv_off = Vec2::new(side as f32 * 1.7 + variant as f32 * 0.4, variant as f32 * 0.3);
        let ops = if side == 0 && lod < 2 { vec![op(0.0, 2.7, 0.05, 2.1)] } else { vec![] };
        wall(b, -w, w, -0.5, top, &ops, 0.12);
        b.uv_off = Vec2::ZERO;
        if side == 0 {
            b.with(translate(0.0, 0.05, 0.0), |b| door(b, 2.7, 2.05, 0.12, door_col, 1, lod, variant as u32 * 5 + 2));
            if lod < 2 && variant < 2 {
                // a concrete lintel over the doors
                b.mat(L_CONCRETE, M_DEFAULT, rgb(0.62, 0.62, 0.6), 0.0);
                b.uv_scale = 0.5;
                b.boxx(Vec3::new(0.0, 2.21, 0.0), Vec3::new(1.6, 0.11, 0.02));
            }
        }
        if variant == 2 && lod == 0 {
            // a steel garage: the sheets are stiffened with pressed ribs
            b.mat(layer, M_DEFAULT, rgb(0.42, 0.46, 0.42), 0.0);
            let n = (w / 0.3) as i32;
            for k in -n..=n {
                if side == 0 && (k as f32 * 0.3).abs() < 1.45 {
                    continue;
                }
                b.boxx(Vec3::new(k as f32 * 0.3, top * 0.5, 0.0), Vec3::new(0.02, top * 0.5, 0.012));
            }
        }
    });
    // roof: a slab tipped to the back under felt, or a shallow ridge of tin
    if variant < 2 {
        b.with(translate(0.0, top, 0.0) * Mat4::from_rotation_x(-0.04), |b| {
            b.mat(L_CRACKED, M_DEFAULT, rgb(0.62, 0.62, 0.6), 0.0);
            b.uv_scale = 0.5;
            slab(b, Vec3::new(0.0, 0.2, 0.0), hx + 0.12, hz + 0.25, 0.2, 0.02);
            b.quad(Vec3::new(-hx - 0.12, 0.0, -hz - 0.25), Vec3::new(hx + 0.12, 0.0, -hz - 0.25), Vec3::new(hx + 0.12, 0.0, hz + 0.25), Vec3::new(-hx - 0.12, 0.0, hz + 0.25));
            b.mat(L_RUBBER, M_DEFAULT, rgb(0.15, 0.15, 0.16), 0.85);
            b.uv_scale = 0.3;
            b.boxx(Vec3::new(0.0, 0.207, 0.0), Vec3::new(hx + 0.13, 0.008, hz + 0.26));
        });
    } else {
        b.mat(L_ROOF, M_DEFAULT, rgb(0.62, 0.64, 0.66), 0.0);
        b.uv_scale = 0.6;
        for s in [-1.0f32, 1.0] {
            b.with(translate(s * (hx + 0.1) * 0.5, top + 0.16, 0.0) * Mat4::from_rotation_z(-s * 0.17), |b| b.boxx(Vec3::ZERO, Vec3::new((hx + 0.12) * 0.51, 0.01, hz + 0.15)));
        }
        b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.42, 0.46, 0.42), 0.0);
        for s in [-1.0f32, 1.0] {
            let ids = [Vec3::new(-hx, top, s * hz), Vec3::new(hx, top, s * hz), Vec3::new(0.0, top + 0.32, s * hz)].map(|p| b.v(p, Vec3::Z * s, Vec2::new(p.x, p.y) * 0.4));
            b.tri(ids[0], ids[1], ids[2]);
        }
    }
    desc(b)
}

// ------------------------------------------------------------------------------------------------ the boiler house and its chimney
fn boiler(lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    let (hx, hz, top) = (BOILER_HALF.x, BOILER_HALF.z, BOILER_HALF.y * 2.0);
    const DEPTH: f32 = 0.3;
    let steel = rgb(0.34, 0.38, 0.36);
    let mut room: u8 = 180;
    faces(&mut b, hx, hz, |b, side, w| {
        // tall works windows between brick piers; the gate in the front, a door in one end
        let n = if side < 2 { 5 } else { 3 };
        let bw = 2.0 * w / n as f32;
        let mut ops: Vec<(Op, u8)> = Vec::new();
        for k in 0..n {
            let cx = -w + (k as f32 + 0.5) * bw;
            if side == 0 && k == 1 {
                ops.push((op(cx, 2.5, 0.08, 3.3), 1));
            } else if side == 0 && k == 4 {
                // (the heating main leaves through this bay)
                ops.push((op(cx, 1.6, 2.9, 4.9), 0));
            } else if side == 3 && k == 1 {
                ops.push((op(cx, 1.0, 0.1, 2.15), 2));
            } else {
                ops.push((op(cx, 1.7, 1.7, 4.9), 0));
            }
        }
        let holes: Vec<Op> = if lod >= 2 { vec![] } else { ops.iter().map(|o| o.0).collect() };
        b.mat(L_BRICK_PATCH, M_DEFAULT, rgb(0.86, 0.84, 0.82), 0.0);
        b.uv_scale = 1.0 / 1.5;
        b.uv_off = Vec2::new(side as f32 * 3.1, 0.2);
        wall(b, -w, w, -0.7, top, &holes, DEPTH);
        b.uv_off = Vec2::ZERO;
        if lod < 2 {
            // piers, a plinth course, a corbelled cornice, a soot-black band at the eaves
            b.mat(L_BRICK_RED, M_DEFAULT, rgb(0.66, 0.62, 0.6), 0.0);
            b.uv_scale = 0.5;
            for k in 0..=n {
                let x = (-w + k as f32 * bw).clamp(-w + 0.3, w - 0.3);
                b.boxx(Vec3::new(x, top * 0.5, 0.0), Vec3::new(0.32, top * 0.5, 0.07));
            }
            for (k, (dy, out)) in [(0.5f32, 0.1f32), (0.34, 0.15), (0.16, 0.2)].iter().enumerate() {
                b.uv_off = Vec2::new(0.0, k as f32 * 0.21);
                b.boxx(Vec3::new(0.0, top - dy + 0.08, 0.0), Vec3::new(w + out, 0.08, *out));
            }
            b.uv_off = Vec2::ZERO;
        }
        for (i, (o, what)) in ops.iter().enumerate() {
            room = room.wrapping_add(1);
            let seed = 7000 + side as u32 * 211 + i as u32 * 29;
            let (cx, cy, ow, oh) = ((o.x0 + o.x1) * 0.5, (o.y0 + o.y1) * 0.5, o.x1 - o.x0, o.y1 - o.y0);
            match what {
                0 => {
                    let wn = Win { w: ow, h: oh, depth: DEPTH, frame: steel, kind: 3, sill: false };
                    b.with(translate(cx, cy, 0.0), |b| window(b, &wn, lod, room, seed * 6 + 3));
                    if lod < 2 {
                        // a sloping brick sill, and here and there a pane replaced with board or tin
                        b.mat(L_CONCRETE, M_DEFAULT, rgb(0.55, 0.55, 0.53), 0.0);
                        b.with(translate(cx, o.y0, 0.0) * Mat4::from_rotation_x(0.3), |b| b.boxx(Vec3::new(0.0, 0.0, -0.1), Vec3::new(ow * 0.5 + 0.06, 0.03, 0.2)));
                        if lod == 0 {
                            for k in 0..3 {
                                let hh = hash2i(seed as i32, k, 61);
                                if h01(hh) < 0.6 {
                                    let (px, py) = (((h01(hh.rotate_left(5)) * 3.0) as i32 - 1) as f32 * ow / 3.0, ((h01(hh.rotate_left(11)) * 5.0) as i32 - 2) as f32 * oh / 5.0);
                                    b.mat(if k == 0 { L_PLANKS } else { L_RUSTPAINT }, M_DEFAULT, rgb(0.5, 0.46, 0.4), 0.0);
                                    b.boxx(Vec3::new(cx + px, cy + py, -DEPTH + 0.065), Vec3::new(ow / 6.0 - 0.02, oh / 10.0 - 0.02, 0.006));
                                }
                            }
                        }
                    }
                }
                1 => {
                    b.with(translate(cx, o.y0, 0.0), |b| door(b, ow, oh, DEPTH, rgb(0.34, 0.4, 0.36), 1, lod, seed));
                    if lod < 2 {
                        b.mat(L_CONCRETE, M_DEFAULT, rgb(0.6, 0.6, 0.58), 0.0);
                        b.boxx(Vec3::new(cx, o.y1 + 0.16, 0.0), Vec3::new(ow * 0.5 + 0.3, 0.16, 0.08));
                    }
                }
                _ => b.with(translate(cx, o.y0, 0.0), |b| door(b, ow, oh, DEPTH, rgb(0.42, 0.4, 0.36), 2, lod, seed)),
            }
        }
        if side == 0 && lod < 2 {
            // where the two pipes of the main come out of the wall: collars of tin
            b.mat(L_PAINT, M_METAL, rgb(0.42, 0.43, 0.45), 0.55);
            for dx in [-0.27f32, 0.27] {
                b.cyl(Vec3::new(4.1 + dx, 0.8, -0.05), Vec3::new(4.1 + dx, 0.8, 0.12), 0.26, 0.26, 5, false, true);
            }
            rain_pipe(b, -w + 1.0, top - 0.3, 0.3, lod);
        }
    });
    // roof: a low-pitched slab under felt, cowls, the flue to the chimney behind
    for s in [-1.0f32, 1.0] {
        felt(&mut b, -hx, hx, lod, 73 + s as u32, |u, v| Vec3::new(lerp(-hx - 0.2, hx + 0.2, u), top + 0.5 * v, s * (hz + 0.2) * (1.0 - v)));
    }
    b.mat(L_BRICK_PATCH, M_DEFAULT, rgb(0.86, 0.84, 0.82), 0.0);
    b.uv_scale = 1.0 / 1.5;
    for s in [-1.0f32, 1.0] {
        let ids = [Vec3::new(s * hx, top, hz), Vec3::new(s * hx, top, -hz), Vec3::new(s * hx, top + 0.5, 0.0)].map(|p| b.v(p, Vec3::X * s, Vec2::new(p.z, p.y)));
        b.tri(ids[0], ids[1], ids[2]);
    }
    if lod < 2 {
        b.mat(L_PAINT, M_METAL, rgb(0.4, 0.41, 0.42), 0.55);
        for x in [-4.5f32, 0.0, 4.5] {
            b.cyl(Vec3::new(x, top + 0.4, 0.0), Vec3::new(x, top + 1.1, 0.0), 0.2, 0.2, 6, false, false);
            b.with(translate(x, top + 1.1, 0.0), |b| b.lathe(&[(0.2, 0.0), (0.38, 0.06), (0.38, 0.3), (0.12, 0.5), (0.0, 0.52)], 6, false));
        }
        // the flue: a steel duct on trestles from the back wall to the foot of the chimney
        b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.44, 0.4, 0.36), 0.0);
        b.uv_scale = 0.4;
        b.tube(&[Vec3::new(2.5, 2.6, -hz + 0.1), Vec3::new(2.5, 2.6, -hz - 1.4), Vec3::new(2.5, 2.9, -hz - 2.6), Vec3::new(2.5, 2.9, -hz - 3.4)], &|_| 0.42, 7, false);
        for z in [-hz - 1.2, -hz - 2.5] {
            for s in [-1.0f32, 1.0] {
                b.boxx(Vec3::new(2.5 + s * 0.4, 1.1, z), Vec3::new(0.04, 1.2, 0.04));
            }
        }
        if lod == 0 {
            for z in [-hz - 0.5, -hz - 1.8, -hz - 3.0] {
                b.cyl(Vec3::new(2.5, 2.6 + if z < -hz - 2.0 { 0.3 } else { 0.0 }, z - 0.03), Vec3::new(2.5, 2.6 + if z < -hz - 2.0 { 0.3 } else { 0.0 }, z + 0.03), 0.45, 0.45, 7, false, false);
            }
        }
    }
    desc(b)
}

fn chimney(lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    let segs = if lod == 0 { 20 } else if lod == 1 { 16 } else { 10 };
    // the pedestal: square, with a cleaning door, sooted
    b.mat(L_BRICK_PATCH, M_DEFAULT, rgb(0.78, 0.76, 0.74), 0.0);
    b.uv_scale = 1.0 / 1.5;
    faces(&mut b, 1.7, 1.7, |b, side, w| {
        let ops = if side == 2 && lod < 2 { vec![op(0.0, 0.8, 1.6, 3.4)] } else { vec![] };
        b.uv_off = Vec2::new(side as f32 * 1.3, 0.0);
        wall(b, -w, w, -0.8, 3.6, &ops, 0.4);
        b.uv_off = Vec2::ZERO;
    });
    b.mat(L_CONCRETE, M_DEFAULT, rgb(0.5, 0.5, 0.48), 0.0);
    b.uv_scale = 0.5;
    slab(&mut b, Vec3::new(0.0, 3.75, 0.0), 1.82, 1.82, 0.16, 0.04);
    // the shaft: brick, tapering, darker with every metre towards the mouth
    let h = 24.0f32;
    let rings = 12;
    for k in 0..rings {
        let (y0, y1) = (3.75 + (h - 3.75) * k as f32 / rings as f32, 3.75 + (h - 3.75) * (k + 1) as f32 / rings as f32);
        let r = |y: f32| lerp(1.42, 0.82, (y - 3.75) / (h - 3.75));
        let g = lerp(0.95, 0.5, (k as f32 / rings as f32).powf(1.6));
        b.mat(L_BRICK_RED, M_DEFAULT, rgb(g, g * 0.97, g * 0.95), 0.0);
        b.uv_scale = 0.5;
        b.cyl(Vec3::new(0.0, y0, 0.0), Vec3::new(0.0, y1, 0.0), r(y0), r(y1), segs, false, false);
        if lod < 2 {
            // an iron hoop at every joint of the lifts
            b.mat(L_RUST, M_METAL, rgb(0.3, 0.25, 0.22), 0.0);
            b.cyl(Vec3::new(0.0, y1 - 0.05, 0.0), Vec3::new(0.0, y1 + 0.05, 0.0), r(y1) + 0.02, r(y1) + 0.02, segs, false, false);
        }
    }
    // the corbelled head
    b.mat(L_BRICK_RED, M_DEFAULT, rgb(0.34, 0.32, 0.31), 0.0);
    b.with(translate(0.0, h, 0.0), |b| b.lathe(&[(0.82, -0.9), (0.95, -0.7), (0.95, -0.25), (1.05, -0.1), (1.05, 0.0), (0.6, 0.0), (0.6, -1.5)], segs, true));
    if lod < 2 {
        // rungs up the side inside safety hoops, a lightning rod
        b.mat(L_RUST, M_METAL, rgb(0.3, 0.25, 0.22), 0.0);
        let r = |y: f32| lerp(1.42, 0.82, (y - 3.75) / (h - 3.75)) + 0.14;
        for s in [-1.0f32, 1.0] {
            b.tube(&[Vec3::new(r(4.2), 4.2, s * 0.2), Vec3::new(r(h - 0.3), h - 0.3, s * 0.2)], &|_| 0.018, 2, false);
        }
        let mut y = 4.4;
        while y < h - 0.4 {
            b.cyl(Vec3::new(r(y), y, -0.2), Vec3::new(r(y), y, 0.2), 0.012, 0.012, 2, false, false);
            y += if lod == 0 { 0.35 } else { 1.4 };
        }
        if lod == 0 {
            let mut y = 7.0;
            while y < h - 1.0 {
                let hoop: Vec<Vec3> = (0..=8).map(|k| {
                    let a = (k as f32 / 8.0 - 0.5) * PI;
                    Vec3::new(r(y) + a.cos() * 0.38, y, a.sin() * 0.36)
                }).collect();
                b.tube(&hoop, &|_| 0.012, 2, false);
                y += 1.6;
            }
        }
        b.cyl(Vec3::new(-0.9, h - 1.0, 0.0), Vec3::new(-0.9, h + 1.8, 0.0), 0.012, 0.008, 2, false, true);
    }
    desc(b)
}

/// The levels of detail of a model (nearest first, one to three of them), the distances at which
/// they change, and how far it is drawn at all.
pub fn model(id: u8) -> (Vec<ModelDesc>, [f32; 2], f32) {
    let three = |f: &dyn Fn(usize) -> ModelDesc| vec![f(0), f(1), f(2)];
    match id {
        T_KHR => (three(&khrushchyovka), [62.0, 190.0], 1e9),
        T_HOUSE_A | T_HOUSE_B | T_HOUSE_C => {
            let spec = house_spec(id);
            (three(&|l| house(&spec, l)), [48.0, 150.0], 1e9)
        }
        T_SHOP => (three(&shop), [46.0, 140.0], 1e9),
        T_BOILER => (three(&boiler), [50.0, 150.0], 1e9),
        T_CHIMNEY => (three(&chimney), [60.0, 170.0], 1e9),
        x if (T_GARAGE..T_GARAGE + 3).contains(&x) => (three(&|l| garage((x - T_GARAGE) as usize, l)), [34.0, 110.0], 1e9),
        _ => crate::town_props::model(id),
    }
}

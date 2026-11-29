//! Procedural village and forest props: izba log houses, sheds, fences, well, bridge, logs, rocks...
use crate::mesh::*;
use crate::render::ModelDesc;
use crate::texgen::*;
use crate::util::*;
use glam::{Mat4, Vec2, Vec3};

fn opaque(b: MeshBuilder) -> ModelDesc {
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}

/// A log with bark/wood sides and ring-textured ends.
fn log(b: &mut MeshBuilder, a: Vec3, c: Vec3, r: f32, segs: usize, side_layer: u8, tint: [u8; 4]) {
    let old = (b.layer, b.col, b.uv_scale);
    b.layer = side_layer;
    // no two logs alike: its own stretch of the texture, its own shade (weathered ones go grey)
    let hsh = hash2i((a.x * 37.0 + a.z * 91.0) as i32, (a.y * 53.0 + c.x * 17.0) as i32, 4242);
    let (h1, h2) = (h01(hsh), h01(hsh.wrapping_mul(2654435761)));
    b.uv_off = Vec2::new(h1 * 7.0, h2 * 5.0);
    let g = 0.86 + 0.26 * h1;
    let grey = 0.3 * h2 * h2;
    let lum = (tint[0] as f32 * 0.3 + tint[1] as f32 * 0.55 + tint[2] as f32 * 0.15) * 1.05;
    let tint = [((tint[0] as f32 * (1.0 - grey) + lum * grey) * g).min(255.0) as u8, ((tint[1] as f32 * (1.0 - grey) + lum * grey) * g).min(255.0) as u8, ((tint[2] as f32 * (1.0 - grey) + lum * grey * 1.03) * g).min(255.0) as u8, tint[3]];
    b.col = tint;
    b.uv_scale = 0.5;
    b.cyl(a, c, r, r, segs, false, false);
    // ends
    b.layer = L_LOG_END;
    // cut ends weather darker than the bark-less sides, and no two are turned the same way
    b.col = rgb(tint[0] as f32 / 255.0 * (0.62 + 0.3 * h2), tint[1] as f32 / 255.0 * (0.6 + 0.3 * h2), tint[2] as f32 / 255.0 * (0.58 + 0.3 * h2));
    let turn = h1 * std::f32::consts::TAU;
    let axis = (c - a).normalize();
    let t = if axis.y.abs() < 0.95 { Vec3::Y.cross(axis).normalize() } else { Vec3::X.cross(axis).normalize() };
    let bt = axis.cross(t);
    for (p, n) in [(a, -axis), (c, axis)] {
        let base = b.mesh.verts.len() as u32;
        b.uv_scale = 1.0;
        b.v(p, n, Vec2::new(0.5, 0.5));
        for i in 0..=segs {
            let ang = i as f32 / segs as f32 * std::f32::consts::TAU;
            b.v(p + (t * ang.cos() + bt * ang.sin()) * r, n, Vec2::new(0.5 + (ang + turn).cos() * 0.45, 0.5 + (ang + turn).sin() * 0.45));
        }
        for i in 0..segs as u32 {
            if n.dot(axis) > 0.0 {
                b.tri(base, base + 1 + i, base + 2 + i);
            } else {
                b.tri(base, base + 2 + i, base + 1 + i);
            }
        }
    }
    b.layer = old.0;
    b.col = old.1;
    b.uv_scale = old.2;
    b.uv_off = Vec2::ZERO;
}

/// Window facing +z, centred at origin of the current transform (on the wall surface).
fn window(b: &mut MeshBuilder, w: f32, h: f32, trim: [u8; 4], shutters: bool, shutter_col: [u8; 4], room: bool) {
    // casing
    b.mat(L_PAINTED, M_DEFAULT, trim, 0.0);
    b.uv_scale = 1.0;
    let d = 0.07;
    let t = 0.11;
    b.rbox(Vec3::new(0.0, h * 0.5 + t * 0.5, d), Vec3::new(w * 0.5 + t, t * 0.5, 0.05), 0.012);
    b.rbox(Vec3::new(0.0, -h * 0.5 - t * 0.5, d), Vec3::new(w * 0.5 + t, t * 0.5, 0.05), 0.012);
    b.rbox(Vec3::new(-w * 0.5 - t * 0.5, 0.0, d), Vec3::new(t * 0.5, h * 0.5, 0.05), 0.012);
    b.rbox(Vec3::new(w * 0.5 + t * 0.5, 0.0, d), Vec3::new(t * 0.5, h * 0.5, 0.05), 0.012);
    // carved pediment and apron (nalichnik)
    b.extrude(&[Vec2::new(-w * 0.5 - 0.22, h * 0.5 + t), Vec2::new(w * 0.5 + 0.22, h * 0.5 + t), Vec2::new(w * 0.5 + 0.16, h * 0.5 + t + 0.1), Vec2::new(0.0, h * 0.5 + t + 0.3), Vec2::new(-w * 0.5 - 0.16, h * 0.5 + t + 0.1)], 0.05);
    let mut apron = vec![Vec2::new(w * 0.5 + 0.16, -h * 0.5 - t), Vec2::new(-w * 0.5 - 0.16, -h * 0.5 - t)];
    for k in 0..=6 {
        let f = k as f32 / 6.0;
        apron.push(Vec2::new(lerp(-w * 0.5 - 0.12, w * 0.5 + 0.12, f), -h * 0.5 - t - 0.1 - 0.09 * (f * std::f32::consts::PI * 3.0).sin().abs()));
    }
    b.with(translate(0.0, 0.0, d), |b| b.extrude(&apron, 0.04));
    // mullions
    b.rbox(Vec3::new(0.0, 0.0, d - 0.01), Vec3::new(0.022, h * 0.5, 0.03), 0.006);
    b.rbox(Vec3::new(0.0, h * 0.18, d - 0.01), Vec3::new(w * 0.5, 0.022, 0.03), 0.006);
    if !room {
        // a blind window: dark glass over a dark recess
        b.mat(L_WHITE, M_PAINT, rgb(0.02, 0.025, 0.03), 0.06);
        b.quad(Vec3::new(-w * 0.5, -h * 0.5, d - 0.02), Vec3::new(w * 0.5, -h * 0.5, d - 0.02), Vec3::new(w * 0.5, h * 0.5, d - 0.02), Vec3::new(-w * 0.5, h * 0.5, d - 0.02));
        if shutters {
            shutter_pair(b, w, h, d, t, shutter_col);
        }
        return;
    }
    // glass (drawn as real, see-through glass)
    b.mat(L_WHITE, M_GLASS, rgb(0.1, 0.12, 0.13), 0.05);
    b.quad(Vec3::new(-w * 0.5, -h * 0.5, d - 0.02), Vec3::new(w * 0.5, -h * 0.5, d - 0.02), Vec3::new(w * 0.5, h * 0.5, d - 0.02), Vec3::new(-w * 0.5, h * 0.5, d - 0.02));
    // behind it: the reveal through the log wall, then a slice of the room
    let (hw, hh) = (w * 0.5, h * 0.5);
    let zr = -0.32;
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.62, 0.56, 0.48), 0.0);
    b.uv_scale = 0.8;
    let c = [Vec3::new(-hw, -hh, 0.0), Vec3::new(hw, -hh, 0.0), Vec3::new(hw, hh, 0.0), Vec3::new(-hw, hh, 0.0)];
    for k in 0..4 {
        let (p, q) = (c[k], c[(k + 1) % 4]);
        b.quad(Vec3::new(p.x, p.y, d - 0.03), Vec3::new(q.x, q.y, d - 0.03), Vec3::new(q.x, q.y, zr), Vec3::new(p.x, p.y, zr));
    }
    // the room is a shallow box a little larger than the opening; its look varies from window to window
    let pick = ((b.xf.w_axis.x * 3.7 + b.xf.w_axis.z * 5.3 + b.xf.w_axis.y).abs() * 10.0) as usize;
    let paper = [rgb(0.62, 0.55, 0.4), rgb(0.42, 0.52, 0.5), rgb(0.66, 0.6, 0.52), rgb(0.5, 0.42, 0.4)][pick % 4];
    let (rw, r0, r1, rd) = (hw + 0.3, -hh - 0.45, hh + 0.25, zr - 0.8);
    b.mat(L_PAINTED, M_ROOM, paper, 0.0);
    b.uv_scale = 0.9;
    b.quad(Vec3::new(-rw, r0, rd), Vec3::new(rw, r0, rd), Vec3::new(rw, r1, rd), Vec3::new(-rw, r1, rd));
    b.quad(Vec3::new(-rw, r0, zr), Vec3::new(-rw, r0, rd), Vec3::new(-rw, r1, rd), Vec3::new(-rw, r1, zr));
    b.quad(Vec3::new(rw, r0, rd), Vec3::new(rw, r0, zr), Vec3::new(rw, r1, zr), Vec3::new(rw, r1, rd));
    b.mat(L_PLANKS, M_ROOM, rgb(0.42, 0.3, 0.2), 0.0);
    b.quad(Vec3::new(-rw, r0, zr), Vec3::new(rw, r0, zr), Vec3::new(rw, r0, rd), Vec3::new(-rw, r0, rd));
    b.mat(L_WHITE, M_ROOM, rgb(0.7, 0.68, 0.62), 0.9);
    b.quad(Vec3::new(-rw, r1, rd), Vec3::new(rw, r1, rd), Vec3::new(rw, r1, zr), Vec3::new(-rw, r1, zr));
    // the inside of the wall round the opening
    b.mat(L_PAINTED, M_ROOM, paper, 0.0);
    b.quad(Vec3::new(rw, r0, zr), Vec3::new(hw, r0, zr), Vec3::new(hw, r1, zr), Vec3::new(rw, r1, zr));
    b.quad(Vec3::new(-hw, r0, zr), Vec3::new(-rw, r0, zr), Vec3::new(-rw, r1, zr), Vec3::new(-hw, r1, zr));
    b.quad(Vec3::new(hw, hh, zr), Vec3::new(-hw, hh, zr), Vec3::new(-hw, r1, zr), Vec3::new(hw, r1, zr));
    b.quad(Vec3::new(hw, r0, zr), Vec3::new(-hw, r0, zr), Vec3::new(-hw, -hh, zr), Vec3::new(hw, -hh, zr));
    // lace curtains drawn half back, hanging in soft folds
    b.mat(L_CANVAS, M_ROOM, rgb(1.0, 0.98, 0.92), 0.0);
    b.uv_scale = 2.0;
    let open = 0.42 + 0.3 * ((pick / 4) % 3) as f32 / 2.0;
    for sx in [-1.0f32, 1.0] {
        b.grid(
            10,
            3,
            sx < 0.0,
            |u, v| {
                let x = sx * lerp(hw + 0.04, hw * (1.0 - open), u);
                let fold = (u * 19.0).sin() * 0.018 * (0.4 + 0.6 * (1.0 - v));
                // gathered in towards the bottom
                let x = x + sx * (1.0 - v) * u * hw * 0.12;
                Vec3::new(x, lerp(-hh - 0.02, hh + 0.02, v), zr + 0.06 + fold)
            },
            |u, v| Vec2::new(u * 0.5, v * h),
        );
    }
    // on some sills: a geranium in a pot
    if pick % 3 != 1 && w > 0.7 {
        let px = if pick % 2 == 0 { -hw * 0.35 } else { hw * 0.4 };
        b.mat(L_WHITE, M_ROOM, rgb(0.5, 0.24, 0.14), 0.7);
        b.with(translate(px, -hh, zr + 0.14), |b| b.lathe(&[(0.0, 0.0), (0.055, 0.0), (0.075, 0.12), (0.07, 0.12)], 12, false));
        b.mat(L_WHITE, M_ROOM, rgb(0.12, 0.3, 0.1), 0.8);
        b.blob(Vec3::new(px, -hh + 0.24, zr + 0.14), Vec3::new(0.13, 0.12, 0.1), 3, |d| (d.x * 9.0).sin() * (d.y * 7.0).cos() * 0.25);
        b.mat(L_WHITE, M_ROOM, rgb(0.75, 0.1, 0.1), 0.7);
        for (ox, oy) in [(-0.06f32, 0.33f32), (0.05, 0.36), (0.0, 0.3)] {
            b.blob(Vec3::new(px + ox, -hh + oy, zr + 0.16), Vec3::splat(0.035), 2, |_| 0.0);
        }
    }
    // a lamp hanging in the room
    b.mat(L_WHITE, M_ROOM, rgb(1.0, 0.8, 0.5), 0.6);
    b.blob(Vec3::new(hw * 0.2, hh + 0.02, zr - 0.45), Vec3::new(0.09, 0.07, 0.09), 3, |_| 0.0);
    if shutters {
        shutter_pair(b, w, h, d, t, shutter_col);
    }
}

fn shutter_pair(b: &mut MeshBuilder, w: f32, h: f32, d: f32, t: f32, shutter_col: [u8; 4]) {
    b.mat(L_PAINTED, M_DEFAULT, shutter_col, 0.0);
    b.uv_scale = 1.0;
    for s in [-1.0f32, 1.0] {
        b.uv_off = Vec2::new((b.xf.w_axis.x * 1.7 + s * 0.37).fract(), (b.xf.w_axis.z * 2.3 + s * 0.61).fract());
        b.rbox(Vec3::new(s * (w * 0.5 + t + w * 0.25 + 0.02), 0.0, d - 0.01), Vec3::new(w * 0.25, h * 0.5 + 0.02, 0.022), 0.008);
        b.rbox(Vec3::new(s * (w * 0.5 + t + w * 0.25 + 0.02), h * 0.3, d + 0.015), Vec3::new(w * 0.25, 0.03, 0.012), 0.004);
        b.rbox(Vec3::new(s * (w * 0.5 + t + w * 0.25 + 0.02), -h * 0.3, d + 0.015), Vec3::new(w * 0.25, 0.03, 0.012), 0.004);
    }
    b.uv_off = Vec2::ZERO;
}

/// Gable roof over a box footprint: ridge along x.
#[allow(clippy::too_many_arguments)]
fn gable_roof(b: &mut MeshBuilder, hx: f32, hz: f32, y0: f32, rise: f32, over: f32, roof_layer: u8, roof_tint: [u8; 4], trim: [u8; 4]) {
    let slope = rise / hz;
    let ez = hz + over;
    let ey = y0 - over * slope;
    let ridge = y0 + rise;
    let ex = hx + over;
    for s in [-1.0f32, 1.0] {
        let (p0, p1, p2, p3) = (Vec3::new(-ex, ey + 0.06, s * ez), Vec3::new(ex, ey + 0.06, s * ez), Vec3::new(ex, ridge + 0.06, 0.0), Vec3::new(-ex, ridge + 0.06, 0.0));
        if roof_layer == L_ROOF {
            // corrugated asbestos-cement sheets: real waves, laid in overlapping courses
            b.mat(L_CONCRETE, M_DEFAULT, roof_tint, 0.0);
            b.uv_scale = 0.6;
            let nrm = Vec3::new(0.0, ez, s * (ridge - ey)).normalize();
            let len = ((ridge - ey).powi(2) + ez * ez).sqrt();
            let courses = (len / 1.25).ceil() as usize;
            let waves = (2.0 * ex / 0.15).round();
            for c in 0..courses {
                let (v0, v1) = (c as f32 / courses as f32, ((c + 1) as f32 / courses as f32 + 0.03).min(1.0));
                // each course lies over the one below, and the sheets are never laid dead straight
                let lift = 0.012 + 0.004 * (c % 2) as f32;
                let shift = h01(hash2i(c as i32, (ex * 10.0) as i32, 77)) * 0.5;
                b.grid(
                    (waves as usize) * 4,
                    1,
                    s < 0.0,
                    |u, v| {
                        let t = lerp(v0, v1, v);
                        let base = Vec3::new(lerp(-ex, ex, u), lerp(ey, ridge, t) + 0.06, s * lerp(ez, 0.0, t));
                        let wave = ((u * waves + shift) * std::f32::consts::TAU).cos() * 0.02;
                        base + nrm * (wave + lift + (1.0 - v) * 0.012)
                    },
                    |u, v| Vec2::new(u * 2.0 * ex, lerp(v0, v1, v) * len),
                );
            }
        } else {
            b.mat(roof_layer, M_DEFAULT, roof_tint, 0.0);
            b.uv_scale = 0.5;
            if s > 0.0 {
                b.quad(p0, p1, p2, p3);
            } else {
                b.quad(p1, p0, p3, p2);
            }
        }
        // underside
        b.mat(L_PLANKS, M_DEFAULT, rgb(0.55, 0.5, 0.45), 0.0);
        let d = Vec3::new(0.0, -0.05, 0.0);
        if s > 0.0 {
            b.quad(p1 + d, p0 + d, p3 + d, p2 + d);
        } else {
            b.quad(p0 + d, p1 + d, p2 + d, p3 + d);
        }
        // barge boards and eaves fascia
        b.mat(L_PAINTED, M_DEFAULT, trim, 0.0);
        b.uv_scale = 1.0;
        for sx in [-1.0f32, 1.0] {
            let a = Vec3::new(sx * ex, ey + 0.0, s * ez);
            let c = Vec3::new(sx * ex, ridge + 0.0, 0.0);
            let mid = (a + c) * 0.5;
            let len = (c - a).length();
            let ang = (c.y - a.y).atan2((c.z - a.z).abs());
            b.with(Mat4::from_translation(mid) * Mat4::from_rotation_x(s * ang), |b| b.rbox(Vec3::ZERO, Vec3::new(0.025, 0.09, len * 0.5 + 0.04), 0.01));
        }
        b.rbox(Vec3::new(0.0, ey, s * ez), Vec3::new(ex, 0.07, 0.022), 0.01);
    }
    // ridge cap: two boards on a timber roof, a folded tin ridge on a slate one
    if roof_layer == L_ROOF {
        b.mat(L_WHITE, M_METAL, rgb(0.5, 0.52, 0.54), 0.5);
        for s in [-1.0f32, 1.0] {
            b.with(translate(0.0, ridge + 0.085, s * 0.1) * Mat4::from_rotation_x(s * slope.atan()), |b| b.rbox(Vec3::ZERO, Vec3::new(ex + 0.02, 0.006, 0.13), 0.004));
        }
        b.cyl(Vec3::new(-ex - 0.02, ridge + 0.1, 0.0), Vec3::new(ex + 0.02, ridge + 0.1, 0.0), 0.022, 0.022, 10, true, true);
    } else {
        b.mat(L_PLANKS, M_DEFAULT, rgb(0.6, 0.57, 0.52), 0.0);
        b.rbox(Vec3::new(0.0, ridge + 0.08, 0.0), Vec3::new(ex, 0.03, 0.11), 0.02);
    }
}

/// An opening in a log wall: (wall: 0 = +z, 1 = -z, 2 = +x, 3 = -x; centre along the wall;
/// half width; bottom; top). The logs stop either side of it.
type Cut = (u8, f32, f32, f32, f32);

fn log_walls(b: &mut MeshBuilder, hx: f32, hz: f32, y0: f32, rows: usize, r: f32, tint: [u8; 4], cuts: &[Cut]) -> f32 {
    let step = r * 1.86;
    // the stretches of a log from `lo` to `hi` that are left once the openings are taken out
    let spans = |wall: u8, y: f32, lo: f32, hi: f32| -> Vec<(f32, f32)> {
        let mut out = vec![(lo, hi)];
        for c in cuts.iter().filter(|c| c.0 == wall && y > c.3 - r * 0.2 && y < c.4 + r * 0.2) {
            let mut next = Vec::new();
            for (a, e) in out {
                if c.1 - c.2 > a {
                    next.push((a, (c.1 - c.2).min(e)));
                }
                if c.1 + c.2 < e {
                    next.push(((c.1 + c.2).max(a), e));
                }
            }
            out = next.into_iter().filter(|(a, e)| e - a > 0.02).collect();
        }
        out
    };
    for k in 0..rows {
        let y = y0 + r + k as f32 * step;
        let j = h01(hash2i(k as i32, 1, 99)) * 0.08;
        for s in [-1.0f32, 1.0] {
            for (a, e) in spans(if s > 0.0 { 0 } else { 1 }, y, -hx - 0.28 - j, hx + 0.28 + j) {
                log(b, Vec3::new(a, y, s * hz), Vec3::new(e, y, s * hz), r, 16, L_LOGS, tint);
            }
            let y2 = y + step * 0.5;
            for (a, e) in spans(if s > 0.0 { 2 } else { 3 }, y2, -hz - 0.28 - j, hz + 0.28 + j) {
                log(b, Vec3::new(s * hx, y2, a), Vec3::new(s * hx, y2, e), r, 16, L_LOGS, tint);
            }
        }
    }
    y0 + r + rows as f32 * step
}

fn gable_fill(b: &mut MeshBuilder, hx: f32, hz: f32, y0: f32, rise: f32, tint: [u8; 4]) {
    b.mat(L_PLANKS, M_DEFAULT, tint, 0.0);
    b.uv_scale = 0.45;
    for s in [-1.0f32, 1.0] {
        let x = s * (hx - 0.02);
        let n = Vec3::new(s, 0.0, 0.0);
        let a = b.v(Vec3::new(x, y0 - 0.1, -hz), n, Vec2::new(0.0, 0.0));
        let c = b.v(Vec3::new(x, y0 - 0.1, hz), n, Vec2::new(2.0 * hz, 0.0));
        let d = b.v(Vec3::new(x, y0 + rise, 0.0), n, Vec2::new(hz, rise));
        if s > 0.0 {
            b.tri(a, d, c);
        } else {
            b.tri(a, c, d);
        }
    }
}

pub fn house(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let (hx, hz) = (4.2, 3.2);
    let wall_tints = [rgb(0.62, 0.50, 0.38), rgb(0.42, 0.36, 0.31), rgb(0.72, 0.58, 0.40), rgb(0.50, 0.44, 0.40)];
    let trims = [rgb(0.30, 0.48, 0.72), rgb(0.92, 0.92, 0.88), rgb(0.28, 0.52, 0.36), rgb(0.70, 0.30, 0.22)];
    let roofs = [rgb(0.8, 0.82, 0.82), rgb(0.62, 0.42, 0.36), rgb(0.7, 0.74, 0.7), rgb(0.55, 0.58, 0.6)];
    let v = variant as usize % 4;
    let (tint, trim, roof) = (wall_tints[v], trims[v], roofs[v]);
    // foundation
    b.mat(L_DRYWALL, M_DEFAULT, rgb(0.9, 0.88, 0.84), 0.0);
    b.uv_scale = 0.6;
    b.boxx(Vec3::new(0.0, -0.3, 0.0), Vec3::new(hx + 0.16, 0.62, hz + 0.16));
    let (wyc, wh, ww) = (0.32 + 1.55, 1.15 * 0.5 + 0.03, 0.9 * 0.5 + 0.03);
    let cuts: [Cut; 6] = [(0, -2.7, ww, wyc - wh, wyc + wh), (0, -0.6, ww, wyc - wh, wyc + wh), (3, -1.3, ww, wyc - wh, wyc + wh), (3, 1.3, ww, wyc - wh, wyc + wh), (2, -0.2, ww, wyc - wh, wyc + wh), (1, -1.0, ww, wyc - wh, wyc + wh)];
    let top = log_walls(&mut b, hx, hz, 0.32, 10, 0.145, tint, &cuts);
    let rise = 2.5;
    gable_fill(&mut b, hx, hz, top, rise, rgb(0.78, 0.72, 0.66));
    gable_roof(&mut b, hx, hz, top, rise, 0.6, L_ROOF, roof, trim);
    // chimney: a brick stack through the roof, flashed in tin where it comes out, corbelled at the top
    {
        let (cx, cz) = (1.3, 0.7);
        let slope = rise / hz;
        let roof_y = top + rise - cz * slope + 0.08;
        let c_top = top + rise * 0.9 + 1.0;
        b.mat(L_BRICK, M_DEFAULT, rgb(0.9, 0.86, 0.82), 0.0);
        b.uv_scale = 1.1;
        b.boxx(Vec3::new(cx, (roof_y - 0.5 + c_top) * 0.5, cz), Vec3::new(0.29, (c_top - roof_y + 0.5) * 0.5, 0.29));
        for (dy, e) in [(0.2f32, 0.325f32), (0.11, 0.355)] {
            b.boxx(Vec3::new(cx, c_top - dy, cz), Vec3::new(e, 0.045, e));
        }
        // tin: an apron lying on the slates all round, an upstand dressed against the brick
        b.mat(L_WHITE, M_METAL, rgb(0.46, 0.48, 0.5), 0.5);
        b.with(translate(cx, roof_y + 0.035, cz) * Mat4::from_rotation_x(slope.atan()), |b| b.rbox(Vec3::ZERO, Vec3::new(0.5, 0.006, 0.56), 0.004));
        b.mat(L_WHITE, M_METAL, rgb(0.3, 0.31, 0.33), 0.55);
        b.boxx(Vec3::new(cx, roof_y + 0.05, cz), Vec3::new(0.3, 0.2, 0.3));
        // mortar cap and a tin cowl on four legs
        b.mat(L_CONCRETE, M_DEFAULT, rgb(0.8, 0.78, 0.74), 0.0);
        b.rbox(Vec3::new(cx, c_top + 0.03, cz), Vec3::new(0.37, 0.035, 0.37), 0.02);
        b.mat(L_WHITE, M_DEFAULT, rgb(0.015, 0.012, 0.01), 0.95);
        b.boxx(Vec3::new(cx, c_top + 0.067, cz), Vec3::new(0.17, 0.004, 0.17));
        b.mat(L_WHITE, M_METAL, rgb(0.3, 0.3, 0.31), 0.55);
        for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            b.cyl(Vec3::new(cx + sx * 0.24, c_top + 0.06, cz + sz * 0.24), Vec3::new(cx + sx * 0.24, c_top + 0.3, cz + sz * 0.24), 0.012, 0.012, 6, false, false);
        }
        for s in [-1.0f32, 1.0] {
            b.with(translate(cx, c_top + 0.36, cz + s * 0.17) * Mat4::from_rotation_x(s * 0.5), |b| b.rbox(Vec3::ZERO, Vec3::new(0.34, 0.005, 0.2), 0.003));
        }
    }
    // windows: front (+z)
    let wy = 0.32 + 1.55;
    let sh = v != 1;
    let shc = trim;
    for x in [-2.7f32, -0.6] {
        b.with(translate(x, wy, hz + 0.13), |b| window(b, 0.9, 1.15, trim, sh, shc, true));
    }
    // side windows
    for (sx, zs) in [(-1.0f32, vec![-1.3f32, 1.3]), (1.0, vec![-0.2])] {
        for z in zs {
            b.with(translate(sx * (hx + 0.13), wy, z) * Mat4::from_rotation_y(sx * std::f32::consts::FRAC_PI_2), |b| window(b, 0.9, 1.15, trim, false, shc, true));
        }
    }
    // back window
    b.with(translate(-1.0, wy, -hz - 0.13) * Mat4::from_rotation_y(std::f32::consts::PI), |b| window(b, 0.9, 1.15, trim, false, shc, true));
    // attic window in the front-facing... gables are on the x ends: small round-ish vent
    for sx in [-1.0f32, 1.0] {
        b.with(translate(sx * (hx + 0.01), top + rise * 0.42, 0.0) * Mat4::from_rotation_y(sx * std::f32::consts::FRAC_PI_2), |b| window(b, 0.55, 0.6, trim, false, shc, false));
    }
    // door + porch on the front right
    let dx = 2.75;
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.4, 0.32), 0.0);
    b.uv_scale = 0.6;
    b.rbox(Vec3::new(dx, 0.32 + 1.02, hz + 0.16), Vec3::new(0.48, 1.0, 0.04), 0.01);
    b.mat(L_PAINTED, M_DEFAULT, trim, 0.0);
    b.rbox(Vec3::new(dx, 0.32 + 2.08, hz + 0.17), Vec3::new(0.62, 0.07, 0.05), 0.01);
    for s in [-1.0f32, 1.0] {
        b.rbox(Vec3::new(dx + s * 0.55, 0.32 + 1.02, hz + 0.17), Vec3::new(0.07, 1.06, 0.05), 0.01);
    }
    b.mat(L_WHITE, M_METAL, rgb(0.25, 0.24, 0.22), 0.5);
    b.rbox(Vec3::new(dx - 0.36, 0.32 + 1.0, hz + 0.22), Vec3::new(0.02, 0.07, 0.025), 0.008);
    // porch
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.62, 0.56, 0.5), 0.0);
    b.uv_scale = 0.5;
    b.boxx(Vec3::new(dx, 0.2, hz + 0.95), Vec3::new(1.05, 0.06, 0.8));
    b.boxx(Vec3::new(dx, 0.02, hz + 1.95), Vec3::new(0.7, 0.05, 0.2));
    b.boxx(Vec3::new(dx, -0.2, hz + 0.95), Vec3::new(0.95, 0.35, 0.7));
    for s in [-1.0f32, 1.0] {
        b.rbox(Vec3::new(dx + s * 0.95, 1.3, hz + 1.65), Vec3::new(0.055, 1.1, 0.055), 0.012);
        b.rbox(Vec3::new(dx + s * 0.95, 0.95, hz + 0.95), Vec3::new(0.03, 0.03, 0.7), 0.008);
    }
    // porch roof
    b.mat(L_ROOF, M_DEFAULT, roof, 0.0);
    let (p0, p1, p2, p3) = (Vec3::new(dx - 1.25, 2.3, hz + 1.9), Vec3::new(dx + 1.25, 2.3, hz + 1.9), Vec3::new(dx + 1.25, 2.75, hz + 0.1), Vec3::new(dx - 1.25, 2.75, hz + 0.1));
    b.quad(p0, p1, p2, p3);
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.46, 0.42), 0.0);
    let d = Vec3::new(0.0, -0.04, 0.0);
    b.quad(p1 + d, p0 + d, p3 + d, p2 + d);
    // bench under the windows
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.55, 0.5, 0.45), 0.0);
    b.rbox(Vec3::new(-1.6, 0.5, hz + 0.5), Vec3::new(1.0, 0.03, 0.17), 0.01);
    for s in [-1.0f32, 1.0] {
        b.boxx(Vec3::new(-1.6 + s * 0.8, 0.2, hz + 0.5), Vec3::new(0.05, 0.28, 0.14));
    }
    opaque(b)
}

/// A small wooden chapel: log nave, shingled roof, a belfry with a tent roof and an onion dome.
/// The porch faces +z.
pub fn chapel() -> ModelDesc {
    let mut b = MeshBuilder::new();
    let logs = rgb(0.5, 0.43, 0.36);
    let trim = rgb(0.9, 0.9, 0.86);
    let shingle = rgb(0.36, 0.33, 0.3);
    // built with the nave along x and the door at +x, then turned to face +z
    b.with(Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2), |b| {
        let (hx, hz) = (3.4, 2.6);
        b.mat(L_BRICK, M_DEFAULT, rgb(0.6, 0.6, 0.6), 0.0);
        b.uv_scale = 0.5;
        b.rbox(Vec3::new(0.0, 0.15, 0.0), Vec3::new(hx + 0.2, 0.3, hz + 0.2), 0.03);
        let top = log_walls(b, hx, hz, 0.4, 13, 0.14, logs, &[]);
        gable_fill(b, hx, hz, top, 2.4, rgb(0.52, 0.47, 0.4));
        gable_roof(b, hx, hz, top, 2.4, 0.45, L_PLANKS, shingle, trim);
        for sx in [-1.5f32, 1.3] {
            b.with(translate(sx, 2.3, hz + 0.14), |b| window(b, 0.55, 1.3, trim, false, trim, false));
            b.with(translate(sx, 2.3, -hz - 0.14) * Mat4::from_rotation_y(std::f32::consts::PI), |b| window(b, 0.55, 1.3, trim, false, trim, false));
        }
        // door, casing, porch steps and a little porch roof on two posts
        b.with(translate(hx + 0.15, 0.0, 0.0) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2), |b| {
            b.mat(L_PLANKS, M_DEFAULT, rgb(0.3, 0.2, 0.14), 0.0);
            b.uv_scale = 0.8;
            b.rbox(Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.6, 1.05, 0.04), 0.01);
            b.mat(L_PAINTED, M_DEFAULT, trim, 0.0);
            b.rbox(Vec3::new(-0.68, 1.5, 0.02), Vec3::new(0.07, 1.12, 0.05), 0.01);
            b.rbox(Vec3::new(0.68, 1.5, 0.02), Vec3::new(0.07, 1.12, 0.05), 0.01);
            b.extrude(&[Vec2::new(-0.8, 2.6), Vec2::new(0.8, 2.6), Vec2::new(0.0, 3.1)], 0.06);
            b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.45, 0.4), 0.0);
            for k in 0..3 {
                b.rbox(Vec3::new(0.0, 0.34 - k as f32 * 0.13, 0.45 + k as f32 * 0.3), Vec3::new(1.0, 0.07, 0.17), 0.01);
            }
            for sx in [-0.95f32, 0.95] {
                b.rbox(Vec3::new(sx, 1.6, 1.15), Vec3::new(0.06, 1.3, 0.06), 0.012);
            }
            b.mat(L_PLANKS, M_DEFAULT, shingle, 0.0);
            for sx in [-1.0f32, 1.0] {
                b.with(translate(sx * 0.6, 3.15, 0.65) * Mat4::from_rotation_z(-sx * 0.6), |b| b.rbox(Vec3::ZERO, Vec3::new(0.75, 0.03, 0.75), 0.01));
            }
        });
        // belfry over the west end
        let (tx, ty) = (1.7, top + 1.5);
        b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.45, 0.39), 0.0);
        b.uv_scale = 0.6;
        b.cyl(Vec3::new(tx, ty, 0.0), Vec3::new(tx, ty + 2.5, 0.0), 0.95, 0.92, 8, false, true);
        b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.95);
        for k in 0..4 {
            let a = k as f32 * std::f32::consts::FRAC_PI_2 + std::f32::consts::FRAC_PI_8;
            b.with(translate(tx, ty + 1.7, 0.0) * Mat4::from_rotation_y(a) * translate(0.0, 0.0, 0.88), |b| b.rbox(Vec3::ZERO, Vec3::new(0.2, 0.4, 0.012), 0.01));
        }
        b.mat(L_PAINTED, M_DEFAULT, trim, 0.0);
        b.cyl(Vec3::new(tx, ty + 2.45, 0.0), Vec3::new(tx, ty + 2.6, 0.0), 1.12, 1.12, 8, true, true);
        b.mat(L_PLANKS, M_DEFAULT, shingle, 0.0);
        b.uv_scale = 0.5;
        b.cyl(Vec3::new(tx, ty + 2.6, 0.0), Vec3::new(tx, ty + 4.5, 0.0), 1.1, 0.14, 8, false, false);
        // onion dome and cross
        b.with(translate(tx, ty + 4.45, 0.0), |b| {
            b.mat(L_WHITE, M_METAL, rgb(0.78, 0.62, 0.22), 0.32);
            b.lathe(&[(0.12, 0.0), (0.15, 0.12), (0.4, 0.34), (0.5, 0.58), (0.44, 0.82), (0.24, 1.05), (0.09, 1.25), (0.035, 1.45), (0.0, 1.47)], 16, false);
            b.rbox(Vec3::new(0.0, 1.95, 0.0), Vec3::new(0.022, 0.5, 0.022), 0.005);
            b.rbox(Vec3::new(0.0, 2.1, 0.0), Vec3::new(0.022, 0.022, 0.26), 0.005);
            b.rbox(Vec3::new(0.0, 2.27, 0.0), Vec3::new(0.022, 0.018, 0.13), 0.005);
            b.with(translate(0.0, 1.75, 0.0) * Mat4::from_rotation_x(0.35), |b| b.rbox(Vec3::ZERO, Vec3::new(0.022, 0.018, 0.17), 0.005));
        });
    });
    opaque(b)
}

pub fn shed(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let (hx, hz) = (2.5, 1.9);
    let tints = [rgb(0.62, 0.58, 0.54), rgb(0.5, 0.45, 0.4), rgb(0.7, 0.64, 0.56)];
    let tint = tints[variant as usize % 3];
    b.mat(L_PLANKS, M_DEFAULT, tint, 0.0);
    b.uv_scale = 0.45;
    let (h_front, h_back) = (2.7, 2.1);
    // walls (plank quads, slightly irregular)
    let p = |x: f32, y: f32, z: f32| Vec3::new(x, y, z);
    b.quad(p(-hx, -0.4, hz), p(hx, -0.4, hz), p(hx, h_front, hz), p(-hx, h_front, hz));
    b.quad(p(hx, -0.4, -hz), p(-hx, -0.4, -hz), p(-hx, h_back, -hz), p(hx, h_back, -hz));
    for s in [-1.0f32, 1.0] {
        let n = Vec3::new(s, 0.0, 0.0);
        let v0 = b.v(p(s * hx, -0.4, -hz), n, Vec2::new(0.0, 0.0));
        let v1 = b.v(p(s * hx, -0.4, hz), n, Vec2::new(2.0 * hz, 0.0));
        let v2 = b.v(p(s * hx, h_front, hz), n, Vec2::new(2.0 * hz, h_front + 0.4));
        let v3 = b.v(p(s * hx, h_back, -hz), n, Vec2::new(0.0, h_back + 0.4));
        if s > 0.0 {
            b.quad_idx(v0, v3, v2, v1);
        } else {
            b.quad_idx(v0, v1, v2, v3);
        }
    }
    // door
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.42, 0.36, 0.3), 0.0);
    b.rbox(Vec3::new(-0.6, 1.0, hz + 0.03), Vec3::new(0.7, 1.05, 0.03), 0.01);
    b.rbox(Vec3::new(-0.6, 1.5, hz + 0.07), Vec3::new(0.72, 0.05, 0.015), 0.005);
    b.rbox(Vec3::new(-0.6, 0.45, hz + 0.07), Vec3::new(0.72, 0.05, 0.015), 0.005);
    // corner posts
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.4, 0.36, 0.33), 0.0);
    for sx in [-1.0f32, 1.0] {
        for sz in [-1.0f32, 1.0] {
            b.rbox(Vec3::new(sx * hx, 1.1, sz * hz), Vec3::new(0.07, 1.6, 0.07), 0.015);
        }
    }
    // roof
    b.mat(L_ROOF, M_DEFAULT, rgb(0.6, 0.5, 0.45), 0.0);
    b.uv_scale = 0.5;
    let o = 0.35;
    let (r0, r1, r2, r3) = (p(-hx - o, h_front + 0.14, hz + o), p(hx + o, h_front + 0.14, hz + o), p(hx + o, h_back - 0.02, -hz - o), p(-hx - o, h_back - 0.02, -hz - o));
    b.quad(r0, r1, r2, r3);
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.45, 0.42, 0.38), 0.0);
    let d = Vec3::new(0.0, -0.05, 0.0);
    b.quad(r1 + d, r0 + d, r3 + d, r2 + d);
    opaque(b)
}

pub fn banya() -> ModelDesc {
    let mut b = MeshBuilder::new();
    let (hx, hz) = (2.3, 1.9);
    let tint = rgb(0.45, 0.37, 0.3);
    b.mat(L_ROCK, M_DEFAULT, rgb(0.7, 0.7, 0.68), 0.0);
    b.boxx(Vec3::new(0.0, -0.3, 0.0), Vec3::new(hx + 0.1, 0.5, hz + 0.1));
    let top = log_walls(&mut b, hx, hz, 0.2, 8, 0.14, tint, &[]);
    gable_fill(&mut b, hx, hz, top, 1.3, rgb(0.6, 0.55, 0.5));
    gable_roof(&mut b, hx, hz, top, 1.3, 0.45, L_PLANKS, rgb(0.5, 0.47, 0.44), rgb(0.5, 0.45, 0.4));
    b.with(translate(-0.9, 1.45, hz + 0.13), |b| window(b, 0.55, 0.5, rgb(0.85, 0.85, 0.8), false, [0; 4], false));
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.4, 0.33, 0.27), 0.0);
    b.rbox(Vec3::new(0.9, 1.05, hz + 0.16), Vec3::new(0.42, 0.85, 0.04), 0.01);
    // stove pipe
    b.mat(L_RUST, M_METAL, rgb(0.45, 0.42, 0.4), 0.0);
    b.cyl(Vec3::new(-1.0, top + 0.5, -0.6), Vec3::new(-1.0, top + 2.1, -0.6), 0.09, 0.09, 8, false, true);
    b.cyl(Vec3::new(-1.0, top + 2.1, -0.6), Vec3::new(-1.0, top + 2.2, -0.6), 0.16, 0.02, 8, true, true);
    opaque(b)
}

pub fn well() -> ModelDesc {
    let mut b = MeshBuilder::new();
    let tint = rgb(0.5, 0.42, 0.34);
    let h = 0.72;
    for k in 0..5 {
        let y = 0.1 + k as f32 * 0.19;
        for s in [-1.0f32, 1.0] {
            log(&mut b, Vec3::new(-h - 0.15, y, s * h), Vec3::new(h + 0.15, y, s * h), 0.1, 14, L_LOGS, tint);
            log(&mut b, Vec3::new(s * h, y + 0.095, -h - 0.15), Vec3::new(s * h, y + 0.095, h + 0.15), 0.1, 14, L_LOGS, tint);
        }
    }
    // dark water inside
    b.mat(L_WHITE, M_DEFAULT, rgb(0.01, 0.012, 0.012), 0.06);
    b.quad(Vec3::new(-h, 0.5, h), Vec3::new(h, 0.5, h), Vec3::new(h, 0.5, -h), Vec3::new(-h, 0.5, -h));
    // posts, roof, windlass
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.45, 0.4), 0.0);
    for s in [-1.0f32, 1.0] {
        b.rbox(Vec3::new(s * (h + 0.12), 1.3, 0.0), Vec3::new(0.06, 1.3, 0.06), 0.015);
    }
    gable_roof(&mut b, 0.95, 0.7, 2.35, 0.5, 0.2, L_PLANKS, rgb(0.52, 0.48, 0.44), rgb(0.5, 0.46, 0.42));
    log(&mut b, Vec3::new(-h - 0.1, 1.55, 0.0), Vec3::new(h + 0.1, 1.55, 0.0), 0.09, 14, L_LOGS, rgb(0.6, 0.5, 0.4));
    b.mat(L_RUST, M_METAL, rgb(0.35, 0.33, 0.32), 0.0);
    b.cyl(Vec3::new(h + 0.1, 1.55, 0.0), Vec3::new(h + 0.4, 1.55, 0.0), 0.015, 0.015, 5, false, false);
    b.cyl(Vec3::new(h + 0.4, 1.55, 0.0), Vec3::new(h + 0.4, 1.3, 0.0), 0.015, 0.015, 5, false, false);
    // bucket
    b.mat(L_RUST, M_METAL, rgb(0.6, 0.6, 0.62), 0.0);
    b.cyl(Vec3::new(0.25, 0.86, h + 0.02), Vec3::new(0.25, 1.14, h + 0.02), 0.11, 0.14, 10, true, false);
    opaque(b)
}

pub fn fence(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(40 + variant as u64);
    let tint = [rgb(0.62, 0.58, 0.54), rgb(0.5, 0.47, 0.44), rgb(0.7, 0.66, 0.6)][variant as usize % 3];
    b.mat(L_PLANKS, M_DEFAULT, tint, 0.0);
    b.uv_scale = 0.5;
    // posts at the section start
    b.rbox(Vec3::new(-1.5, 0.5, -0.05), Vec3::new(0.055, 0.85, 0.055), 0.015);
    // rails
    for y in [0.38f32, 0.98] {
        b.rbox(Vec3::new(0.0, y, -0.03), Vec3::new(1.5, 0.045, 0.022), 0.008);
    }
    // pickets
    let n = 15;
    for k in 0..n {
        let x = -1.5 + 0.1 + k as f32 * (3.0 - 0.1) / n as f32;
        if variant == 2 && rng.chance(0.12) {
            continue;
        }
        let hgt = 1.12 + rng.sf() * 0.05;
        let tilt = rng.sf() * 0.035;
        let g = rng.range(0.82, 1.08);
        b.col = rgb(tint[0] as f32 / 255.0 * g, tint[1] as f32 / 255.0 * g, tint[2] as f32 / 255.0 * g);
        b.with(translate(x, 0.05, 0.0) * Mat4::from_rotation_z(tilt), |b| {
            b.extrude(&[Vec2::new(-0.04, 0.0), Vec2::new(0.04, 0.0), Vec2::new(0.04, hgt - 0.06), Vec2::new(0.0, hgt), Vec2::new(-0.04, hgt - 0.06)], 0.02);
        });
    }
    opaque(b)
}

pub fn wood_pile(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(70 + variant as u64);
    for row in 0..6 {
        let n = 9 - (row / 2);
        for k in 0..n {
            let r = rng.range(0.085, 0.12);
            let x = (k as f32 - (n as f32 - 1.0) * 0.5) * 0.225 + if row % 2 == 1 { 0.11 } else { 0.0 } + rng.sf() * 0.01;
            let y = 0.1 + row as f32 * 0.19;
            let l = rng.range(0.42, 0.5);
            let g = rng.range(0.75, 1.1);
            let layer = if rng.chance(0.5) { L_BARK_BIRCH } else { L_LOGS };
            log(&mut b, Vec3::new(x, y, -l), Vec3::new(x, y, l), r, 14, layer, rgb(0.8 * g, 0.72 * g, 0.62 * g));
        }
    }
    // side stakes
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.45, 0.4), 0.0);
    for s in [-1.0f32, 1.0] {
        b.rbox(Vec3::new(s * 1.12, 0.65, 0.0), Vec3::new(0.035, 0.75, 0.035), 0.01);
    }
    opaque(b)
}

pub fn pole() -> ModelDesc {
    let mut b = MeshBuilder::new();
    log(&mut b, Vec3::new(0.0, -0.5, 0.0), Vec3::new(0.02, 7.4, 0.0), 0.11, 14, L_LOGS, rgb(0.42, 0.38, 0.34));
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.42, 0.38, 0.34), 0.0);
    b.rbox(Vec3::new(0.02, 6.9, 0.0), Vec3::new(0.05, 0.05, 0.75), 0.01);
    b.mat(L_WHITE, M_DEFAULT, rgb(0.85, 0.87, 0.85), 0.25);
    for z in [-0.65f32, -0.3, 0.3, 0.65] {
        b.cyl(Vec3::new(0.02, 6.95, z), Vec3::new(0.02, 7.1, z), 0.035, 0.025, 6, false, true);
    }
    // brace
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.4, 0.36, 0.32), 0.0);
    b.with(translate(0.02, 6.55, 0.3) * Mat4::from_rotation_x(0.8), |b| b.rbox(Vec3::ZERO, Vec3::new(0.02, 0.02, 0.42), 0.005));
    b.with(translate(0.02, 6.55, -0.3) * Mat4::from_rotation_x(-0.8), |b| b.rbox(Vec3::ZERO, Vec3::new(0.02, 0.02, 0.42), 0.005));
    opaque(b)
}

/// Unit log along x: length 1, radius 1 (scaled per instance).
pub fn lying_log() -> ModelDesc {
    let mut b = MeshBuilder::new();
    log(&mut b, Vec3::new(-0.5, 0.0, 0.0), Vec3::new(0.5, 0.0, 0.0), 1.0, 14, L_BARK_SPRUCE, rgb(0.8, 0.78, 0.74));
    // fix uv density along the (scaled) axis
    for v in &mut b.mesh.verts {
        if v.params[0] == L_BARK_SPRUCE {
            v.uv = [v.uv[0] * 0.25, (v.pos[0] + 0.5) * 3.0];
        }
    }
    opaque(b)
}

pub fn stump(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let h = if variant == 0 { 0.45 } else { 0.7 };
    b.mat(L_BARK_SPRUCE, M_DEFAULT, rgb(0.8, 0.76, 0.72), 0.0);
    b.uv_scale = 0.6;
    b.lathe(&[(0.48, -0.25), (0.36, 0.0), (0.29, 0.18), (0.27, h)], 12, false);
    b.mat(L_LOG_END, M_DEFAULT, rgb(0.85, 0.8, 0.7), 0.0);
    let base = b.mesh.verts.len() as u32;
    b.uv_scale = 1.0;
    b.v(Vec3::new(0.0, h + 0.02, 0.0), Vec3::Y, Vec2::new(0.5, 0.5));
    for i in 0..=12 {
        let a = i as f32 / 12.0 * std::f32::consts::TAU;
        b.v(Vec3::new(a.cos() * 0.27, h, a.sin() * 0.27), Vec3::Y, Vec2::new(0.5 + a.cos() * 0.45, 0.5 + a.sin() * 0.45));
    }
    for i in 0..12u32 {
        b.tri(base, base + 2 + i, base + 1 + i);
    }
    opaque(b)
}

pub fn rock(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_STONE, M_DEFAULT, rgb(0.86, 0.84, 0.8), 0.0);
    b.uv_scale = 0.42;
    let seed = 300 + variant as u32 * 17;
    // a boulder is a lump cut by a few flat fracture planes, weathered round at the edges
    let mut rng = Rng::new(900 + variant as u64 * 31);
    let planes: Vec<(Vec3, f32)> = (0..7).map(|_| (rng.unit_vec(), rng.range(0.62, 0.9))).collect();
    b.blob(Vec3::ZERO, Vec3::ONE, 14, |d| {
        let mut r = 1.0 + fbm3(d * 1.4 + Vec3::splat(variant as f32 * 3.0), 3, seed) * 0.3;
        for (n, dist) in &planes {
            let c = d.dot(*n);
            if c > 0.05 {
                r = r.min(dist / c);
            }
        }
        r - 1.0 + fbm3(d * 5.5, 2, seed + 9) * 0.035
    });
    opaque(b)
}

pub fn bridge() -> ModelDesc {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(555);
    let (hl, hw) = (9.5f32, 2.75f32);
    // deck planks across (top at y = 0)
    let n = (2.0 * hl / 0.24) as i32;
    for k in 0..n {
        let x = -hl + 0.12 + k as f32 * 0.24;
        let g = rng.range(0.75, 1.05);
        b.mat(L_PLANKS, M_DEFAULT, rgb(0.62 * g, 0.56 * g, 0.5 * g), 0.0);
        b.uv_scale = 0.45;
        let dz = rng.sf() * 0.06;
        b.with(translate(x, -0.035 - rng.f() * 0.008, dz) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2 + rng.sf() * 0.008), |b| b.boxx(Vec3::ZERO, Vec3::new(hw, 0.035, 0.11)));
    }
    // running boards along the wheel tracks
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.55, 0.5, 0.45), 0.0);
    for s in [-1.0f32, 1.0] {
        b.boxx(Vec3::new(0.0, 0.012, s * 1.02), Vec3::new(hl, 0.014, 0.36));
    }
    // longitudinal log beams
    for z in [-2.3f32, -0.8, 0.8, 2.3] {
        log(&mut b, Vec3::new(-hl - 0.4, -0.24, z), Vec3::new(hl + 0.4, -0.24, z), 0.17, 14, L_LOGS, rgb(0.45, 0.38, 0.32));
    }
    // piles and cross beams
    for x in [-6.0f32, 0.0, 6.0] {
        for z in [-2.4f32, 0.0, 2.4] {
            log(&mut b, Vec3::new(x, -4.5, z), Vec3::new(x, -0.4, z), 0.16, 14, L_LOGS, rgb(0.36, 0.31, 0.27));
        }
        log(&mut b, Vec3::new(x, -0.55, -2.9), Vec3::new(x, -0.55, 2.9), 0.15, 14, L_LOGS, rgb(0.42, 0.36, 0.3));
    }
    // railings
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.55, 0.5, 0.45), 0.0);
    for s in [-1.0f32, 1.0] {
        let mut x = -hl + 0.3;
        while x <= hl {
            b.rbox(Vec3::new(x, 0.45, s * (hw - 0.08)), Vec3::new(0.05, 0.5, 0.05), 0.012);
            x += 2.35;
        }
        b.rbox(Vec3::new(0.0, 0.9, s * (hw - 0.08)), Vec3::new(hl, 0.04, 0.035), 0.01);
        b.rbox(Vec3::new(0.0, 0.5, s * (hw - 0.08)), Vec3::new(hl, 0.035, 0.025), 0.008);
        // wheel guard logs
        log(&mut b, Vec3::new(-hl, 0.09, s * (hw - 0.3)), Vec3::new(hl, 0.09, s * (hw - 0.3)), 0.09, 14, L_LOGS, rgb(0.5, 0.43, 0.36));
    }
    opaque(b)
}

pub fn hay_stack(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_HAY, M_DEFAULT, rgb(1.0, 0.95, 0.85), 0.0);
    b.uv_scale = 0.5;
    let seed = 800 + variant as u32;
    b.blob(Vec3::new(0.0, 0.5, 0.0), Vec3::new(1.7, 2.1, 1.7), 16, |d| {
        let squash = if d.y < 0.0 { -0.2 * d.y.abs() } else { 0.0 };
        // a stack sags and tufts stick out of it
        fbm3(d * 2.0, 3, seed) * 0.12 + fbm3(d * 9.0, 2, seed + 3) * 0.035 + squash
    });
    // centre pole
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.45, 0.4), 0.0);
    b.cyl(Vec3::new(0.0, 2.3, 0.0), Vec3::new(0.05, 3.2, 0.0), 0.04, 0.03, 6, false, true);
    opaque(b)
}

pub fn barrel(variant: u8) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let tint = if variant == 0 { rgb(0.25, 0.4, 0.6) } else { rgb(0.6, 0.25, 0.2) };
    b.mat(L_RUST, M_DEFAULT, tint, 0.0);
    b.uv_scale = 0.8;
    b.lathe(&[(0.29, 0.0), (0.3, 0.02), (0.3, 0.28), (0.315, 0.3), (0.3, 0.32), (0.3, 0.58), (0.315, 0.6), (0.3, 0.62), (0.3, 0.88), (0.29, 0.9), (0.275, 0.9), (0.27, 0.87)], 28, false);
    b.cyl(Vec3::new(0.0, 0.004, 0.0), Vec3::new(0.0, 0.0, 0.0), 0.29, 0.29, 28, false, true);
    b.cyl(Vec3::new(0.0, 0.866, 0.0), Vec3::new(0.0, 0.87, 0.0), 0.27, 0.27, 28, false, true);
    b.mat(L_WHITE, M_METAL, rgb(0.3, 0.3, 0.3), 0.45);
    b.cyl(Vec3::new(0.15, 0.87, 0.05), Vec3::new(0.15, 0.89, 0.05), 0.035, 0.03, 10, false, true);
    opaque(b)
}

pub fn sign() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.46, 0.42), 0.0);
    b.rbox(Vec3::new(0.0, 0.9, 0.0), Vec3::new(0.045, 1.2, 0.045), 0.01);
    b.mat(L_PAINTED, M_DEFAULT, rgb(0.9, 0.86, 0.7), 0.0);
    b.with(Mat4::from_rotation_z(0.03), |b| b.rbox(Vec3::new(0.0, 1.75, 0.06), Vec3::new(0.62, 0.17, 0.018), 0.008));
    // arrow notch painted dark
    b.mat(L_WHITE, M_DEFAULT, rgb(0.08, 0.08, 0.08), 0.8);
    b.rbox(Vec3::new(-0.05, 1.75, 0.082), Vec3::new(0.38, 0.022, 0.004), 0.002);
    b.rbox(Vec3::new(0.33, 1.79, 0.082) , Vec3::new(0.08, 0.02, 0.004), 0.002);
    b.rbox(Vec3::new(0.33, 1.71, 0.082), Vec3::new(0.08, 0.02, 0.004), 0.002);
    opaque(b)
}

/// Distant terrain surrounding the playable area: a coarse forest-coloured mesh.
pub fn far_terrain() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_WHITE, M_DEFAULT, rgb(1.0, 1.0, 1.0), 0.95);
    let n = 160usize;
    let ext = 3600.0f32;
    // non-uniform grid: denser near the centre
    let coord = |i: usize| -> f32 {
        let t = i as f32 / n as f32 * 2.0 - 1.0;
        t.signum() * (t.abs().powf(1.9)) * ext
    };
    let hf = |x: f32, z: f32| -> f32 {
        let inside = x.abs().max(z.abs());
        let drop = if inside < 205.0 { -6.0 - (205.0 - inside) * 0.5 } else { -1.2 * (1.0 - smoothstep(205.0, 260.0, inside)) };
        crate::world::far_height(x, z) + drop
    };
    let base = b.mesh.verts.len() as u32;
    for j in 0..=n {
        for i in 0..=n {
            let (x, z) = (coord(i), coord(j));
            let h = hf(x, z);
            let e = 12.0;
            let nrm = Vec3::new(hf(x - e, z) - hf(x + e, z), 2.0 * e, hf(x, z - e) - hf(x, z + e)).normalize();
            let nz = fbm2(x / 90.0, z / 90.0, 3, 77, 0) * 0.5 + 0.5;
            let nz2 = fbm2(x / 17.0, z / 17.0, 2, 79, 0) * 0.5 + 0.5;
            let g = 0.55 + nz * 0.5;
            b.col = rgb(0.035 * g + nz2 * 0.012, 0.062 * g + nz2 * 0.02, 0.028 * g);
            b.v(Vec3::new(x, h, z), nrm, Vec2::new(x * 0.1, z * 0.1));
        }
    }
    let w = n as u32 + 1;
    for j in 0..n as u32 {
        for i in 0..n as u32 {
            let (x0, z0, x1, z1) = (coord(i as usize), coord(j as usize), coord(i as usize + 1), coord(j as usize + 1));
            // hole under the playable area
            if x0.abs().max(x1.abs()) < 150.0 && z0.abs().max(z1.abs()) < 150.0 {
                continue;
            }
            let a = base + j * w + i;
            b.quad_idx(a, a + w, a + w + 1, a + 1);
        }
    }
    opaque(b)
}

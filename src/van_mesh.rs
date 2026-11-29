//! The second vehicle: a forward-control 4x4 van, the kind whose whole body is one rounded loaf.
//! The shell is a single skin swept from tail to nose; windows and wheel arches are cut out of it.
use crate::mesh::*;
use crate::render::ModelDesc;
use crate::texgen::*;
use crate::util::*;
use glam::{Mat4, Vec2, Vec3};

const PAINT: [f32; 3] = [0.2, 0.25, 0.17];
pub const STEER_HUB: Vec3 = Vec3::new(1.5, 0.9, -0.42);
const XR: f32 = -2.2;
const XF: f32 = 2.15;
const HW: f32 = 0.95;
const YB: f32 = -0.12;
const YT: f32 = 1.6;
const ARCH_R: f32 = 0.5;
const ARCH_Y: f32 = -0.065;
const AXLE: f32 = 1.15;
const ROOF: [f32; 3] = [0.5, 0.49, 0.43];
const GUTTER_Y: f32 = 1.425;

fn rake(x: f32, y: f32) -> f32 {
    saturate((x - 1.2) / 0.95) * 0.22 * smoothstep(0.7, 1.6, y)
}
fn side_z(y: f32) -> f32 {
    HW * (1.0 - 0.06 * smoothstep(0.6, 1.6, y)) + 0.008 * (-((y - 0.62) / 0.022).powi(2)).exp()
}

/// A point of a rounded rectangle (half size hw x hh, corner radius r) at fraction u of the way round,
/// starting under the middle and going out to +z first.
fn section(u: f32, hw: f32, hh: f32, r: f32) -> Vec2 {
    let per = 4.0 * (hw + hh);
    let mut d = u.rem_euclid(1.0) * per;
    let p = if d < hw {
        Vec2::new(d, -hh)
    } else {
        d -= hw;
        if d < 2.0 * hh {
            Vec2::new(hw, -hh + d)
        } else {
            d -= 2.0 * hh;
            if d < 2.0 * hw {
                Vec2::new(hw - d, hh)
            } else {
                d -= 2.0 * hw;
                if d < 2.0 * hh { Vec2::new(-hw, hh - d) } else { Vec2::new(-hw + (d - 2.0 * hh), -hh) }
            }
        }
    };
    let r = r.min(hw).min(hh);
    let q = p.clamp(Vec2::new(-(hw - r), -(hh - r)), Vec2::new(hw - r, hh - r));
    q + (p - q).normalize_or_zero() * r
}

/// Windows: (face, a0, a1, y0, y1) with a = x on the sides (face 0), z on the front (1) and rear (2).
const WINDOWS: [(u8, f32, f32, f32, f32); 8] = [
    (0, 1.02, 1.7, 0.78, 1.32),
    (0, 0.15, 0.85, 0.78, 1.32),
    (0, -0.85, -0.1, 0.78, 1.32),
    (0, -1.85, -1.1, 0.78, 1.32),
    (1, 0.05, 0.78, 0.78, 1.34),
    (1, -0.78, -0.05, 0.78, 1.34),
    (2, 0.1, 0.7, 0.85, 1.3),
    (2, -0.7, -0.1, 0.85, 1.3),
];

pub fn body() -> (ModelDesc, Mesh) {
    let mut b = MeshBuilder::new();
    let mut g = MeshBuilder::new();
    let (nu, n_face, n_fil, n_mid) = (224usize, 30usize, 22usize, 136usize);
    let (hh, yc, rc, fil) = ((YT - YB) * 0.5, (YT + YB) * 0.5, 0.2f32, 0.3f32);
    // stations from the middle of the tail to the middle of the nose: (x, half width, half height)
    let mut st: Vec<(f32, f32, f32)> = Vec::new();
    for i in 0..n_face {
        let t = (i as f32 + 0.15) / n_face as f32;
        st.push((XR, (HW - fil) * t, (hh - fil) * t));
    }
    for i in 0..=n_fil {
        let a = i as f32 / n_fil as f32 * std::f32::consts::FRAC_PI_2;
        st.push((XR + fil * (1.0 - a.cos()), HW - fil + fil * a.sin(), hh - fil + fil * a.sin()));
    }
    for i in 1..n_mid {
        st.push((lerp(XR + fil, XF - fil, i as f32 / n_mid as f32), HW, hh));
    }
    for i in (0..=n_fil).rev() {
        let a = i as f32 / n_fil as f32 * std::f32::consts::FRAC_PI_2;
        st.push((XF - fil * (1.0 - a.cos()), HW - fil + fil * a.sin(), hh - fil + fil * a.sin()));
    }
    for i in (0..n_face).rev() {
        let t = (i as f32 + 0.15) / n_face as f32;
        st.push((XF, (HW - fil) * t, (hh - fil) * t));
    }
    let nv = st.len();
    let mut pos = vec![Vec3::ZERO; nv * nu];
    for (j, (x, hw, hhh)) in st.iter().enumerate() {
        for i in 0..nu {
            let s = section(i as f32 / nu as f32, *hw, *hhh, rc * (hw / HW).min(1.0));
            let y = yc + s.y;
            // the sides lean in above the waist, with a pressed rib along it; the nose leans back
            let z = s.x * (side_z(y) / HW);
            pos[j * nu + i] = Vec3::new(x - rake(*x, y), y, z);
        }
    }
    let at = |j: usize, i: usize| j * nu + (i % nu);
    // which way each vertex faces: 0 side, 1 front, 2 rear, 3 other
    let mut face = vec![3u8; nv * nu];
    for j in 1..nv - 1 {
        for i in 0..nu {
            let n = (pos[at(j, i + 1)] - pos[at(j, i + nu - 1)]).cross(pos[at(j + 1, i)] - pos[at(j - 1, i)]).normalize_or_zero();
            face[at(j, i)] = if n.z.abs() > 0.8 { 0 } else if n.x > 0.6 { 1 } else if n.x < -0.6 { 2 } else { 3 };
        }
    }
    for i in 0..nu {
        face[at(0, i)] = 2;
        face[at(nv - 1, i)] = 1;
    }
    // straighten the edges of the openings: vertices near an edge move onto it
    let eps = 0.021;
    for k in 0..pos.len() {
        let p = &mut pos[k];
        for (f, a0, a1, y0, y1) in WINDOWS {
            if face[k] != f {
                continue;
            }
            let a = if f == 0 { p.x } else { p.z };
            if a > a0 - eps && a < a1 + eps && p.y > y0 - eps && p.y < y1 + eps {
                let mut na = a;
                if (a - a0).abs() < eps { na = a0 } else if (a - a1).abs() < eps { na = a1 }
                if (p.y - y0).abs() < eps { p.y = y0 } else if (p.y - y1).abs() < eps { p.y = y1 }
                if f == 0 { p.x = na } else { p.z = na }
            }
        }
        // wheel arches: a circle cut through each flank
        if p.z.abs() > 0.6 {
            for ax in [AXLE, -AXLE] {
                let d = Vec2::new(p.x - ax, p.y - ARCH_Y);
                if (d.length() - ARCH_R).abs() < eps && p.y > YB - 0.01 {
                    let q = d.normalize() * ARCH_R;
                    p.x = ax + q.x;
                    p.y = ARCH_Y + q.y;
                }
            }
        }
    }
    // what each cell is: 0 metal, 1 open (arch), 2 window
    let cell = |c: Vec3, f: u8| -> u8 {
        // (the floor pan stops at the wheel tub: its edge must not show as a bar across the arch)
        if c.z.abs() > 0.38 && [AXLE, -AXLE].iter().any(|ax| Vec2::new(c.x - ax, c.y - ARCH_Y).length() < ARCH_R) {
            return 1;
        }
        for (wf, a0, a1, y0, y1) in WINDOWS {
            let a = if wf == 0 { c.x } else { c.z };
            if wf == f && a > a0 && a < a1 && c.y > y0 && c.y < y1 {
                return 2;
            }
        }
        0
    };
    b.mat(L_PAINT, M_PAINT, rgb(PAINT[0], PAINT[1], PAINT[2]), 0.0);
    let base = b.mesh.verts.len() as u32;
    for j in 0..nv {
        for i in 0..nu {
            let p = pos[at(j, i)];
            let (jm, jp) = (j.saturating_sub(1), (j + 1).min(nv - 1));
            let mut n = (pos[at(j, i + 1)] - pos[at(j, i + nu - 1)]).cross(pos[at(jp, i)] - pos[at(jm, i)]).normalize_or_zero();
            if j == 0 { n = Vec3::NEG_X } else if j == nv - 1 { n = Vec3::X }
            // the floor pan and the sills are black underseal
            // ... and the roof above the gutter is the pale grey of every works bus
            b.col = if p.y < YB + 0.07 { rgb(0.03, 0.03, 0.03) } else if p.y > GUTTER_Y { rgb(ROOF[0], ROOF[1], ROOF[2]) } else { rgb(PAINT[0], PAINT[1], PAINT[2]) };
            b.v(p, n, Vec2::new(p.x * 0.7 + p.z * 0.3, p.y * 0.7 + p.z * 0.3));
        }
    }
    g.mat(L_WHITE, M_GLASS, rgb(1.0, 1.0, 1.0), 0.0);
    for j in 0..nv - 1 {
        for i in 0..nu {
            let ids = [at(j, i), at(j, i + 1), at(j + 1, i + 1), at(j + 1, i)];
            let c = (pos[ids[0]] + pos[ids[1]] + pos[ids[2]] + pos[ids[3]]) * 0.25;
            // (a cell belongs to the face most of its corners belong to)
            let f = ids.iter().map(|k| face[*k]).min().unwrap();
            match cell(c, f) {
                0 => b.quad_idx(base + ids[0] as u32, base + ids[3] as u32, base + ids[2] as u32, base + ids[1] as u32),
                2 => {
                    let n = (pos[ids[1]] - pos[ids[0]]).cross(pos[ids[3]] - pos[ids[0]]).normalize_or_zero() * -1.0;
                    let q: Vec<u32> = ids.iter().map(|k| g.v(pos[*k], n, Vec2::ZERO)).collect();
                    g.quad_idx(q[0], q[3], q[2], q[1]);
                }
                _ => {}
            }
        }
    }
    // the two end caps
    for (j, x, n) in [(0usize, XR, Vec3::NEG_X), (nv - 1, XF, Vec3::X)] {
        let c = b.v(Vec3::new(x - rake(x, yc), yc, 0.0), n, Vec2::ZERO);
        for i in 0..nu as u32 {
            b.tri(c, base + at(j, i as usize) as u32, base + at(j, i as usize + 1) as u32);
        }
    }
    // ---- rubber seals round every pane, lips round the arches
    b.detail = 1;
    b.mat(L_RUBBER, M_RUBBER, rgb(0.03, 0.03, 0.03), 0.0);
    for (f, a0, a1, y0, y1) in WINDOWS {
        let r = 0.03;
        let mut ring: Vec<Vec2> = Vec::new();
        for (cx, cy, s) in [(a1 - r, y0 + r, -1.5708f32), (a1 - r, y1 - r, 0.0), (a0 + r, y1 - r, 1.5708), (a0 + r, y0 + r, 3.1416)] {
            for k in 0..=5 {
                let a = s + k as f32 / 5.0 * 1.5708;
                ring.push(Vec2::new(cx + a.cos() * r, cy + a.sin() * r));
            }
        }
        ring.push(ring[0]);
        for sgn in if f == 0 { vec![-1.0f32, 1.0] } else { vec![1.0] } {
            let path: Vec<Vec3> = ring.iter().map(|q| match f {
                0 => Vec3::new(q.x, q.y, sgn * (side_z(q.y) + 0.002)),
                1 => Vec3::new(XF - rake(XF, q.y) + 0.002, q.y, q.x),
                _ => Vec3::new(XR - 0.002, q.y, q.x),
            }).collect();
            b.tube(&path, &|_| 0.014, 6, false);
        }
    }
    b.mat(L_PAINT, M_PAINT, rgb(PAINT[0] * 0.8, PAINT[1] * 0.8, PAINT[2] * 0.8), 0.0);
    for ax in [AXLE, -AXLE] {
        for sgn in [-1.0f32, 1.0] {
            let lip: Vec<Vec3> = (0..=28).map(|k| {
                let a = -0.11 + k as f32 / 28.0 * (std::f32::consts::PI + 0.22);
                let y = ARCH_Y + a.sin() * ARCH_R;
                Vec3::new(ax + a.cos() * ARCH_R, y, sgn * (side_z(y) + 0.004))
            }).collect();
            b.tube(&lip, &|_| 0.018, 6, false);
            // the wheel tub behind it
            b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.9);
            b.grid(20, 2, sgn > 0.0, |u, v| {
                let a = u * std::f32::consts::PI;
                Vec3::new(ax + a.cos() * (ARCH_R + 0.01), ARCH_Y + a.sin() * (ARCH_R + 0.01), sgn * lerp(0.4, 0.93, v))
            }, |u, v| Vec2::new(u, v));
            b.grid(20, 1, sgn < 0.0, |u, v| {
                let a = u * std::f32::consts::PI;
                Vec3::new(ax + a.cos() * (ARCH_R + 0.01) * v, ARCH_Y + a.sin() * (ARCH_R + 0.01) * v, sgn * 0.4)
            }, |u, v| Vec2::new(u, v));
            b.mat(L_PAINT, M_PAINT, rgb(PAINT[0] * 0.8, PAINT[1] * 0.8, PAINT[2] * 0.8), 0.0);
        }
    }
    b.detail = 2;
    let chrome = |b: &mut MeshBuilder| {
        b.mat(L_WHITE, M_METAL, rgb(0.9, 0.9, 0.92), 0.085);
    };
    let nose = |y: f32| XF - rake(XF, y);
    // ---- the face: round lamps in plated rims, indicators, a pressed grille, the bumper
    for s in [-1.0f32, 1.0] {
        let c = Vec3::new(nose(0.42) - 0.012, 0.42, s * 0.62);
        crate::vehicle_mesh::lamp(&mut b, &mut g, c + Vec3::new(0.058, 0.0, 0.0), 1.0, 0.109, 0.05, 0.022, M_LAMP_HEAD, rgb(0.92, 0.92, 0.9), rgb(1.0, 1.0, 1.0));
        chrome(&mut b);
        b.with(Mat4::from_translation(c) * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2), |b| b.lathe(&[(0.107, 0.056), (0.119, 0.066), (0.133, 0.052), (0.14, 0.008), (0.136, 0.0)], 28, false));
        b.mat(L_WHITE, M_DEFAULT, rgb(0.9, 0.42, 0.04), 0.2);
        b.with(Mat4::from_translation(Vec3::new(nose(0.66) + 0.004, 0.66, s * 0.66)) * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2), |b| b.lathe(&[(0.0, 0.03), (0.035, 0.024), (0.05, 0.006), (0.05, 0.0)], 20, false));
        // tail lamps
        b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.5);
        b.rbox(Vec3::new(XR - 0.01, 0.52, s * 0.78), Vec3::new(0.016, 0.115, 0.062), 0.014);
        for (y, kind, bowl, tint) in [(0.575f32, M_LAMP_TAIL, rgb(0.9, 0.04, 0.02), rgb(0.95, 0.06, 0.03)), (0.465, M_METAL, rgb(0.95, 0.6, 0.2), rgb(1.0, 0.5, 0.05))] {
            let c = Vec3::new(XR - 0.03, y, s * 0.78);
            chrome(&mut b);
            b.with(Mat4::from_translation(c) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2), |b| b.lathe(&[(0.052, -0.004), (0.056, 0.006), (0.05, 0.012), (0.046, 0.006)], 16, false));
            crate::vehicle_mesh::lamp(&mut b, &mut g, c, -1.0, 0.046, 0.016, 0.012, kind, bowl, tint);
        }
        // mirrors on their stalks
        chrome(&mut b);
        let m0 = Vec3::new(1.78, 1.05, s * 0.93);
        let m1 = Vec3::new(1.9, 1.12, s * 1.16);
        b.tube(&[m0, (m0 + m1) * 0.5 + Vec3::Y * 0.03, m1], &|_| 0.009, 6, false);
        b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.5);
        b.rbox(m1 + Vec3::new(0.0, 0.0, s * 0.02), Vec3::new(0.02, 0.1, 0.07), 0.018);
        b.mat(L_WHITE, M_METAL, rgb(0.97, 0.98, 0.99), 0.02);
        b.boxx(m1 + Vec3::new(-0.0215, 0.0, s * 0.02), Vec3::new(0.002, 0.088, 0.06));
        // door handles
        chrome(&mut b);
        for x in [0.95f32, 0.02, -2.0] {
            b.rbox(Vec3::new(x, 0.66, s * (side_z(0.66) + 0.012)), Vec3::new(0.06, 0.012, 0.012), 0.008);
        }
        // door seams: a fine dark groove down the flank
        b.mat(L_WHITE, M_DEFAULT, rgb(0.01, 0.01, 0.01), 0.8);
        for x in [1.86f32, 0.93, 0.0, -1.0] {
            let seam: Vec<Vec3> = (0..=18).map(|k| {
                let y = lerp(0.02, 1.4, k as f32 / 18.0);
                Vec3::new(x - rake(x, y), y, s * (side_z(y) + 0.001))
            }).collect();
            b.tube(&seam, &|_| 0.0045, 4, false);
        }
        // wipers
        b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.5);
        b.tube(&[Vec3::new(nose(0.74) + 0.012, 0.74, s * 0.2), Vec3::new(nose(1.0) + 0.014, 1.0, s * 0.42), Vec3::new(nose(1.22) + 0.014, 1.22, s * 0.6)], &|_| 0.006, 5, false);
    }
    // grille: slots pressed between the lamps
    b.mat(L_WHITE, M_DEFAULT, rgb(0.01, 0.01, 0.01), 0.7);
    for k in 0..6 {
        let y = 0.3 + k as f32 * 0.05;
        b.rbox(Vec3::new(nose(y) + 0.001, y, 0.0), Vec3::new(0.004, 0.014, 0.36), 0.004);
    }
    // a plated frame round the grille
    chrome(&mut b);
    let frame: Vec<Vec3> = [(0.265f32, -0.39f32), (0.265, 0.39), (0.585, 0.39), (0.585, -0.39), (0.265, -0.39)].iter().map(|(y, z)| Vec3::new(nose(*y) + 0.004, *y, *z)).collect();
    b.tube(&frame, &|_| 0.011, 6, false);
    for (x, sgn) in [(XF + 0.07, 1.0f32), (XR - 0.07, -1.0)] {
        b.mat(L_PAINT, M_PAINT, rgb(0.42, 0.42, 0.39), 0.5);
        let rail: Vec<Vec3> = [-0.93f32, -0.88, -0.6, 0.0, 0.6, 0.88, 0.93].iter().map(|z| Vec3::new(x - sgn * if z.abs() > 0.9 { 0.14 } else if z.abs() > 0.8 { 0.03 } else { 0.0 }, 0.02, *z)).collect();
        b.tube(&rail, &|_| 0.055, 12, true);
        for z in [-0.5f32, 0.5] {
            b.cyl(Vec3::new(x, 0.02, z), Vec3::new(x - sgn * 0.2, 0.02, z), 0.03, 0.03, 8, false, false);
        }
    }
    // ---- what is pressed into and hung on the shell
    b.detail = 1;
    for sgn in [-1.0f32, 1.0] {
        // the rain gutter along the edge of the roof, turned down at both ends
        b.mat(L_PAINT, M_PAINT, rgb(PAINT[0] * 0.9, PAINT[1] * 0.9, PAINT[2] * 0.9), 0.0);
        let gut: Vec<Vec3> = (0..=24)
            .map(|k| {
                let t = k as f32 / 24.0;
                let x = lerp(XR + 0.16, XF - 0.42, t);
                let y = GUTTER_Y - 0.1 * (smoothstep(0.08, 0.0, t) + smoothstep(0.93, 1.0, t));
                Vec3::new(x - rake(x, y), y, sgn * (side_z(y) + 0.011))
            })
            .collect();
        b.tube(&gut, &|i| if i == 0 || i == 24 { 0.005 } else { 0.015 }, 6, true);
        // the waist moulding, and the swage low on the flank between the arches
        let waist: Vec<Vec3> = (0..=20).map(|k| Vec3::new(lerp(XR + 0.2, XF - 0.24, k as f32 / 20.0), 0.62, sgn * (side_z(0.62) + 0.004))).collect();
        b.tube(&waist, &|i| if i == 0 || i == 20 { 0.004 } else { 0.013 }, 6, true);
        for (x0, x1) in [(XR + 0.22, -AXLE - 0.56), (-AXLE + 0.56, AXLE - 0.56), (AXLE + 0.56, XF - 0.24)] {
            b.tube(&[Vec3::new(x0, 0.16, sgn * (side_z(0.16) + 0.003)), Vec3::new((x0 + x1) * 0.5, 0.16, sgn * (side_z(0.16) + 0.003)), Vec3::new(x1, 0.16, sgn * (side_z(0.16) + 0.003))], &|i| if i == 1 { 0.01 } else { 0.003 }, 6, true);
        }
        // hinges: two barrels on every door, bolted through
        b.mat(L_RUST, M_DEFAULT, rgb(0.11, 0.105, 0.1), 0.6);
        for x in [1.86f32, 0.93, -1.0] {
            for y in [0.25f32, 0.7] {
                b.cyl(Vec3::new(x - rake(x, y) + 0.014, y - 0.04, sgn * (side_z(y) + 0.012)), Vec3::new(x - rake(x, y) + 0.014, y + 0.04, sgn * (side_z(y) + 0.012)), 0.012, 0.012, 8, true, true);
                b.boxx(Vec3::new(x - rake(x, y) - 0.03, y, sgn * (side_z(y) + 0.004)), Vec3::new(0.035, 0.028, 0.005));
            }
        }
        // the engine breathes through louvres behind the front door
        b.mat(L_WHITE, M_DEFAULT, rgb(0.012, 0.012, 0.012), 0.8);
        for k in 0..5 {
            let y = 0.3 + k as f32 * 0.045;
            b.boxx(Vec3::new(0.46, y, sgn * (side_z(y) + 0.001)), Vec3::new(0.15, 0.011, 0.004));
        }
        // mud flaps behind every wheel
        b.mat(L_RUBBER, M_RUBBER, rgb(0.04, 0.04, 0.04), 0.0);
        for ax in [AXLE, -AXLE] {
            b.boxx(Vec3::new(ax - 0.57, -0.2, sgn * 0.75), Vec3::new(0.007, 0.15, 0.17));
        }
        // tow eyes under the front bumper
        b.mat(L_PAINT, M_PAINT, rgb(0.42, 0.045, 0.03), 0.5);
        let ring: Vec<Vec3> = (0..=10).map(|k| {
            let a = k as f32 / 10.0 * std::f32::consts::TAU;
            Vec3::new(XF + 0.07 + a.cos() * 0.045, -0.085 + a.sin() * 0.045, sgn * 0.5)
        }).collect();
        b.tube(&ring, &|_| 0.013, 6, false);
    }
    // the fuel filler on the left flank, its cap on a chain; a vent hatch in the roof; an aerial
    b.mat(L_WHITE, M_DEFAULT, rgb(0.015, 0.015, 0.015), 0.6);
    b.cyl(Vec3::new(-0.55, 0.42, -(side_z(0.42) - 0.01)), Vec3::new(-0.55, 0.42, -(side_z(0.42) + 0.004)), 0.06, 0.06, 16, false, true);
    b.mat(L_WHITE, M_METAL, rgb(0.6, 0.6, 0.58), 0.3);
    b.cyl(Vec3::new(-0.55, 0.42, -(side_z(0.42) + 0.004)), Vec3::new(-0.55, 0.42, -(side_z(0.42) + 0.03)), 0.04, 0.036, 12, false, true);
    b.mat(L_PAINT, M_PAINT, rgb(ROOF[0], ROOF[1], ROOF[2]), 0.0);
    b.rbox(Vec3::new(-0.5, YT + 0.012, 0.0), Vec3::new(0.3, 0.02, 0.26), 0.018);
    b.mat(L_WHITE, M_METAL, rgb(0.5, 0.5, 0.5), 0.3);
    b.cyl(Vec3::new(1.5, 1.52, 0.8), Vec3::new(1.42, 2.25, 0.82), 0.004, 0.002, 4, false, true);
    b.detail = 2;
    // the maker's name in bright letters under the screen
    b.decal(decal::BADGE_VAN, Vec3::new(nose(0.685) + 0.004, 0.685, 0.0), Vec3::new(0.0, 0.0, -0.2), Vec3::new(0.0, 0.032, 0.0), 0.3);
    // number plates on the bumpers
    b.decal(decal::PLATE_VAN, Vec3::new(XF + 0.129, 0.03, 0.0), Vec3::new(0.0, 0.0, -0.18), Vec3::new(0.0, 0.06, 0.0), 0.45);
    b.decal(decal::PLATE_VAN, Vec3::new(XR - 0.129, 0.03, -0.32), Vec3::new(0.0, 0.0, 0.18), Vec3::new(0.0, 0.06, 0.0), 0.45);
    // roof rack: two rails on six feet, three cross bars
    chrome(&mut b);
    for z in [-0.62f32, 0.62] {
        b.tube(&[Vec3::new(-1.7, 1.72, z), Vec3::new(1.0, 1.72, z)], &|_| 0.014, 8, true);
        for x in [-1.6f32, -0.35, 0.9] {
            b.cyl(Vec3::new(x, 1.58, z), Vec3::new(x, 1.72, z), 0.012, 0.012, 6, false, false);
        }
    }
    for x in [-1.6f32, -0.35, 0.9] {
        b.tube(&[Vec3::new(x, 1.72, -0.62), Vec3::new(x, 1.72, 0.62)], &|_| 0.012, 8, false);
    }
    // axles and the two differentials, seen under the sills
    b.mat(L_RUST, M_DEFAULT, rgb(0.1, 0.09, 0.085), 0.6);
    for ax in [AXLE, -AXLE] {
        b.cyl(Vec3::new(ax, -0.07, -0.42), Vec3::new(ax, -0.07, 0.42), 0.045, 0.045, 10, false, false);
        b.ellipsoid(Vec3::new(ax, -0.07, 0.12), Vec3::new(0.13, 0.13, 0.11), 14, 10, |_| 0.0);
    }
    b.cyl(Vec3::new(AXLE, -0.05, 0.12), Vec3::new(-AXLE, -0.05, 0.12), 0.025, 0.025, 8, false, false);
    // ---- inside: floor, the engine cover between the seats, dash, seats, bench
    b.mat(L_RUBBER, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.7);
    // (the floor goes round the wheel tubs, not through them)
    b.rbox(Vec3::new(-0.05, 0.03, 0.0), Vec3::new(2.05, 0.02, 0.38), 0.01);
    for sgn in [-1.0f32, 1.0] {
        for (x0, x1) in [(-2.1f32, -AXLE - 0.53), (-AXLE + 0.53, AXLE - 0.53), (AXLE + 0.53, 2.0)] {
            b.rbox(Vec3::new((x0 + x1) * 0.5, 0.03, sgn * 0.64), Vec3::new((x1 - x0) * 0.5, 0.02, 0.26), 0.01);
        }
    }
    b.mat(L_LEATHER, M_DEFAULT, rgb(0.12, 0.11, 0.1), 0.0);
    b.uv_scale = 1.5;
    b.rbox(Vec3::new(1.18, 0.3, 0.0), Vec3::new(0.42, 0.3, 0.26), 0.06);
    b.mat(L_PAINT, M_DEFAULT, rgb(PAINT[0] * 0.8, PAINT[1] * 0.8, PAINT[2] * 0.8), 0.5);
    b.uv_scale = 0.7;
    b.rbox(Vec3::new(1.78, 0.62, 0.0), Vec3::new(0.09, 0.1, 0.86), 0.04);
    for (z, r) in [(-0.52f32, 0.06f32), (-0.34, 0.06), (-0.2, 0.03)] {
        let c = Vec3::new(1.685, 0.64, z);
        b.mat(L_WHITE, M_METAL, rgb(0.9, 0.9, 0.92), 0.085);
        b.with(Mat4::from_translation(c) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2), |b| b.lathe(&[(r, 0.0), (r + 0.008, 0.004), (r + 0.006, 0.01), (r, 0.008)], 24, false));
        b.mat(L_WHITE, M_DEFAULT, rgb(0.015, 0.015, 0.015), 0.4);
        b.cyl(c, c - Vec3::X * 0.004, r, r, 24, false, true);
    }
    {
        let fx = 1.688;
        // dial rings and needles on the three instruments
        for (z, r, a) in [(-0.52f32, 0.06f32, 0.7f32), (-0.34, 0.06, -0.5), (-0.2, 0.03, 0.2)] {
            b.mat(L_WHITE, M_DEFAULT, rgb(0.72, 0.7, 0.6), 0.5);
            b.with(Mat4::from_translation(Vec3::new(fx - 0.0045, 0.64, z)) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2), |b| b.lathe(&[(r * 0.7, 0.0), (r * 0.84, 0.0)], 24, true));
            b.mat(L_WHITE, M_DEFAULT, rgb(0.8, 0.2, 0.05), 0.4);
            b.with(Mat4::from_translation(Vec3::new(fx - 0.006, 0.64, z)) * Mat4::from_rotation_x(a), |b| b.boxx(Vec3::new(0.0, r * 0.35, 0.0), Vec3::new(0.001, r * 0.42, 0.0025)));
        }
        // a row of toggles with their tell-tales above, the choke and the hand throttle below
        for k in 0..5 {
            let z = -0.06 + k as f32 * 0.062;
            b.mat(L_WHITE, M_METAL, rgb(0.8, 0.8, 0.8), 0.25);
            b.cyl(Vec3::new(fx, 0.6, z), Vec3::new(fx - 0.004, 0.6, z), 0.011, 0.011, 8, false, true);
            b.cyl(Vec3::new(fx - 0.004, 0.6, z), Vec3::new(fx - 0.03, 0.6 + if k % 2 == 0 { 0.012 } else { -0.012 }, z), 0.0045, 0.006, 6, false, true);
            if k < 3 {
                b.mat(L_WHITE, M_DEFAULT, [rgb(0.6, 0.05, 0.03), rgb(0.06, 0.4, 0.1), rgb(0.08, 0.16, 0.55)][k], 0.2);
                b.cyl(Vec3::new(fx, 0.675, z), Vec3::new(fx - 0.007, 0.675, z), 0.011, 0.009, 10, false, true);
            }
        }
        b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.4);
        for z in [0.0f32, 0.09] {
            b.cyl(Vec3::new(fx, 0.545, z), Vec3::new(fx - 0.03, 0.545, z), 0.005, 0.005, 6, false, false);
            b.cyl(Vec3::new(fx - 0.03, 0.545, z), Vec3::new(fx - 0.045, 0.545, z), 0.016, 0.016, 10, true, true);
        }
        // glove box with its knob, a grab rail for the passenger, the works plate
        b.mat(L_PAINT, M_DEFAULT, rgb(PAINT[0] * 0.62, PAINT[1] * 0.62, PAINT[2] * 0.62), 0.5);
        b.boxx(Vec3::new(fx, 0.61, 0.52), Vec3::new(0.005, 0.065, 0.2));
        b.mat(L_WHITE, M_METAL, rgb(0.8, 0.8, 0.8), 0.2);
        b.cyl(Vec3::new(fx - 0.004, 0.655, 0.52), Vec3::new(fx - 0.02, 0.655, 0.52), 0.01, 0.012, 8, false, true);
        b.mat(L_RUST, M_DEFAULT, rgb(0.07, 0.07, 0.07), 0.5);
        b.tube(&[Vec3::new(fx, 0.71, 0.3), Vec3::new(fx - 0.05, 0.725, 0.33), Vec3::new(fx - 0.05, 0.725, 0.71), Vec3::new(fx, 0.71, 0.74)], &|_| 0.009, 6, false);
        b.decal(decal::DATA_PLATE, Vec3::new(fx - 0.001, 0.555, 0.26), Vec3::new(0.0, 0.0, 0.055), Vec3::new(0.0, 0.028, 0.0), 0.35);
        // levers on the engine cover: gears, and the two for the transfer box
        for (p0, p1, kr, kc) in [(Vec3::new(1.27, 0.6, 0.0), Vec3::new(1.2, 0.9, -0.1), 0.026f32, rgb(0.02, 0.02, 0.02)), (Vec3::new(1.02, 0.6, 0.08), Vec3::new(0.99, 0.78, 0.1), 0.02, rgb(0.5, 0.04, 0.03)), (Vec3::new(1.02, 0.6, 0.16), Vec3::new(1.0, 0.76, 0.19), 0.02, rgb(0.02, 0.02, 0.02))] {
            b.mat(L_WHITE, M_METAL, rgb(0.6, 0.6, 0.6), 0.3);
            b.cyl(p0, p1, 0.008, 0.007, 6, false, false);
            b.mat(L_WHITE, M_DEFAULT, kc, 0.35);
            b.ellipsoid(p1, Vec3::splat(kr), 8, 6, |_| 0.0);
            b.mat(L_RUBBER, M_RUBBER, rgb(0.03, 0.03, 0.03), 0.0);
            b.cyl(p0, p0.lerp(p1, 0.22), 0.03, 0.012, 8, false, false);
        }
        // the mirror on its stalk, two visors folded up against the roof
        b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.5);
        b.rbox(Vec3::new(1.86, 1.3, 0.0), Vec3::new(0.012, 0.035, 0.11), 0.01);
        b.cyl(Vec3::new(1.87, 1.33, 0.0), Vec3::new(1.93, 1.4, 0.0), 0.006, 0.006, 5, false, false);
        b.mat(L_WHITE, M_METAL, rgb(0.97, 0.98, 0.99), 0.02);
        b.boxx(Vec3::new(1.8465, 1.3, 0.0), Vec3::new(0.001, 0.03, 0.1));
        b.mat(L_LEATHER, M_DEFAULT, rgb(0.1, 0.095, 0.085), 0.0);
        for z in [-0.42f32, 0.42] {
            b.with(Mat4::from_translation(Vec3::new(1.84, 1.42, z)) * Mat4::from_rotation_z(-0.5), |b| b.rbox(Vec3::ZERO, Vec3::new(0.075, 0.009, 0.25), 0.008));
        }
    }
    b.mat(L_RUST, M_DEFAULT, rgb(0.08, 0.08, 0.08), 0.6);
    b.cyl(STEER_HUB + Vec3::new(0.03, -0.03, 0.0), Vec3::new(1.85, 0.1, -0.42), 0.02, 0.02, 10, false, false);
    let seat = |b: &mut MeshBuilder, x: f32, z: f32, hw: f32| {
        b.mat(L_LEATHER, M_DEFAULT, rgb(0.34, 0.26, 0.2), 0.0);
        b.uv_scale = 1.5;
        b.rbox(Vec3::new(x, 0.46, z), Vec3::new(0.22, 0.06, hw), 0.045);
        b.with(Mat4::from_translation(Vec3::new(x - 0.25, 0.82, z)) * Mat4::from_rotation_z(0.12), |b| b.rbox(Vec3::ZERO, Vec3::new(0.05, 0.32, hw), 0.045));
        b.mat(L_RUST, M_DEFAULT, rgb(0.07, 0.07, 0.07), 0.6);
        b.rbox(Vec3::new(x, 0.23, z), Vec3::new(0.18, 0.18, hw - 0.05), 0.02);
    };
    seat(&mut b, 1.0, -0.42, 0.22);
    seat(&mut b, 1.0, 0.42, 0.22);
    seat(&mut b, -0.25, 0.0, 0.7);
    seat(&mut b, -1.25, 0.0, 0.7);
    (ModelDesc { opaque: b.finish(), cutout: Mesh::default() }, g.finish())
}

//! The hero vehicle: an original heavy bonneted 6x6 truck in the spirit of the big Soviet
//! off-roaders of the 1960s-70s. Chassis frame: +X forward, +Y up, +Z right. Origin at hub height.
use crate::mesh::*;
use crate::render::ModelDesc;
use crate::texgen::*;
use crate::util::*;
use glam::{Mat4, Vec2, Vec3};

/// Axle positions along X: front, bogie front, bogie rear.
pub const AXLES_X: [f32; 3] = [2.30, -1.60, -2.95];
pub const TRACK_HALF: f32 = 1.02;
pub const WHEEL_R: f32 = 0.64;
pub const WHEEL_W: f32 = 0.44;
/// Driver's eye point and steering wheel hub (left-hand drive: left is -Z).
pub const EYE: Vec3 = Vec3::new(0.30, 1.86, -0.52);
pub const STEER_HUB: Vec3 = Vec3::new(0.80, 1.56, -0.52);
pub const GAUGE_SPEED: Vec3 = Vec3::new(1.012, 1.47, -0.64);
pub const GAUGE_RPM: Vec3 = Vec3::new(1.012, 1.47, -0.40);
pub const LAMP_POS: [Vec3; 2] = [Vec3::new(3.22, 0.98, -0.80), Vec3::new(3.22, 0.98, 0.80)];
pub const HOOK: Vec3 = Vec3::new(3.52, 0.4, 0.0);
pub const EXHAUST: Vec3 = Vec3::new(-0.44, 2.72, 0.98);

const PAINT: [f32; 3] = [0.052, 0.155, 0.275];
const PAINT_LIGHT: [f32; 3] = [0.72, 0.70, 0.62];
const INTERIOR: [f32; 3] = [0.20, 0.24, 0.19];
const FRAME_COL: [f32; 3] = [0.03, 0.03, 0.033];

/// A bent tube has no corners: run a smooth curve through the given points.
fn smooth3(pts: &[Vec3], sub: usize) -> Vec<Vec3> {
    let n = pts.len();
    let mut out = Vec::with_capacity((n - 1) * sub + 1);
    for i in 0..n - 1 {
        let p0 = pts[i.saturating_sub(1)];
        let (p1, p2) = (pts[i], pts[i + 1]);
        let p3 = pts[(i + 2).min(n - 1)];
        for k in 0..sub {
            let t = k as f32 / sub as f32;
            let (t2, t3) = (t * t, t * t * t);
            out.push(0.5 * ((2.0 * p1) + (p2 - p0) * t + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2 + (3.0 * p1 - p0 - 3.0 * p2 + p3) * t3));
        }
    }
    out.push(pts[n - 1]);
    out
}

fn paint(b: &mut MeshBuilder) {
    b.mat(L_PAINT, M_PAINT, rgb(PAINT[0], PAINT[1], PAINT[2]), 0.0);
    b.uv_scale = 0.7;
}
fn light_paint(b: &mut MeshBuilder) {
    b.mat(L_PAINT, M_PAINT, rgb(PAINT_LIGHT[0], PAINT_LIGHT[1], PAINT_LIGHT[2]), 0.0);
    b.uv_scale = 0.7;
}
fn interior(b: &mut MeshBuilder) {
    b.mat(L_PAINT, M_DEFAULT, rgb(INTERIOR[0], INTERIOR[1], INTERIOR[2]), 0.55);
    b.uv_scale = 0.7;
}
fn dark(b: &mut MeshBuilder) {
    b.mat(L_RUST, M_DEFAULT, rgb(FRAME_COL[0] * 3.2, FRAME_COL[1] * 3.0, FRAME_COL[2] * 2.8), 0.6);
    b.uv_scale = 1.0;
}
fn steel(b: &mut MeshBuilder, v: f32, rough: f32) {
    b.mat(L_WHITE, M_METAL, rgb(v, v, v * 1.02), rough);
}
/// Polished plating: smooth enough for the mirror pass to trace what it reflects.
fn chrome(b: &mut MeshBuilder) {
    b.mat(L_WHITE, M_METAL, rgb(0.9, 0.9, 0.92), 0.085);
}
fn rubber(b: &mut MeshBuilder) {
    b.mat(L_RUBBER, M_RUBBER, rgb(0.045, 0.045, 0.047), 0.0);
    b.uv_scale = 2.0;
}

/// A lamp looking along x (`fwd` = 1 forwards, -1 backwards) from `c`: a silvered bowl with its bulb,
/// behind a lens of real glass. `kind` is M_LAMP_HEAD or M_LAMP_TAIL (or M_METAL for a lamp that never lights);
/// `bowl` the colour of the reflector, `tint` of the lens (pure white = clear pressed glass with ribs).
pub fn lamp(b: &mut MeshBuilder, g: &mut MeshBuilder, c: Vec3, fwd: f32, r: f32, depth: f32, bulge: f32, kind: u8, bowl: [u8; 4], tint: [u8; 4]) {
    let m = Mat4::from_translation(c) * Mat4::from_rotation_z(-fwd * std::f32::consts::FRAC_PI_2);
    b.mat(L_WHITE, kind, bowl, 0.12);
    b.with(m, |b| {
        b.lathe(&[(r, 0.0), (r * 0.9, -depth * 0.38), (r * 0.64, -depth * 0.76), (r * 0.3, -depth * 0.96), (0.0, -depth)], 24, false);
        // the bulb on its stalk, and the little cap that hides its filament from the road
        b.cyl(Vec3::new(0.0, -depth, 0.0), Vec3::new(0.0, -depth * 0.42, 0.0), r * 0.09, r * 0.12, 10, false, true);
    });
    b.mat(L_WHITE, M_METAL, rgb(0.8, 0.8, 0.82), 0.2);
    b.with(m, |b| b.cyl(Vec3::new(0.0, -depth * 0.3, 0.0), Vec3::new(0.0, -depth * 0.18, 0.0), r * 0.16, r * 0.12, 10, true, true));
    g.mat(L_WHITE, M_GLASS, tint, 0.0);
    g.uv_off = Vec2::new(100.0, 0.0);
    g.with(m, |g| g.lathe(&[(r, 0.0), (r * 0.8, bulge * 0.58), (r * 0.44, bulge * 0.9), (0.0, bulge)], 24, false));
    g.uv_off = Vec2::ZERO;
}

// ------------------------------------------------------------------------------------------------ wheel
/// Wheel with axis along local +Z (outer face at +Z), centred at the origin.
pub fn wheel() -> ModelDesc {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let mut b = MeshBuilder::new();
    let r = WHEEL_R - 0.032;
    let hw = WHEEL_W * 0.5;
    let to_z = Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2);
    b.with(to_z, |b| {
        rubber(b);
        let prof = [
            (0.275, -hw + 0.04),
            (0.32, -hw + 0.012),
            (0.42, -hw - 0.014),
            (0.52, -hw - 0.008),
            (r - 0.04, -hw + 0.02),
            (r - 0.009, -hw + 0.06),
            (r, -hw * 0.45),
            (r, hw * 0.45),
            (r - 0.009, hw - 0.06),
            (r - 0.04, hw - 0.02),
            (0.52, hw + 0.008),
            (0.42, hw + 0.014),
            (0.32, hw - 0.012),
            (0.275, hw - 0.04),
        ];
        b.lathe(&prof, 64, false);
        // deep chevron lugs: each a bar that runs from the shoulder in towards the middle, swept back,
        // thick at the shoulder and tapering, with a small block between every two on the centre line
        let n = 26;
        for k in 0..n {
            for side in [-1.0f32, 1.0] {
                let ang = (k as f32 + if side > 0.0 { 0.5 } else { 0.0 }) / n as f32 * std::f32::consts::TAU;
                // the bar itself, in three pieces that follow the curve of the tread
                for (j, (along, back, wid, hgt)) in [(0.2f32, 0.0f32, 0.05f32, 0.026f32), (0.52, 0.028, 0.044, 0.028), (0.84, 0.062, 0.04, 0.026)].iter().enumerate() {
                    let m = Mat4::from_rotation_y(ang - side * back * 0.0 + back) * translate(r - 0.008 - if j == 2 { 0.012 } else { 0.0 }, side * hw * along, 0.0) * Mat4::from_rotation_x(side * 0.55);
                    b.with(m, |b| b.rbox(Vec3::new(0.014, 0.0, 0.0), Vec3::new(*hgt, hw * 0.19, *wid), 0.015));
                }
                // shoulder block wrapping down onto the sidewall
                let m2 = Mat4::from_rotation_y(ang + 0.062 + side * 0.0) * translate(r - 0.05, side * (hw - 0.004), 0.0) * Mat4::from_rotation_z(-side * 0.5);
                b.with(m2, |b| b.rbox(Vec3::ZERO, Vec3::new(0.06, 0.018, 0.04), 0.014));
            }
            let ang = (k as f32 + 0.25) / n as f32 * std::f32::consts::TAU;
            b.with(Mat4::from_rotation_y(ang) * translate(r - 0.004, 0.0, 0.0), |b| b.rbox(Vec3::new(0.01, 0.0, 0.0), Vec3::new(0.02, hw * 0.1, 0.022), 0.006));
        }
        // sidewall: a raised band and the bead protector
        for side in [-1.0f32, 1.0] {
            b.lathe(&[(0.44, side * (hw + 0.012)), (0.455, side * (hw + 0.02)), (0.5, side * (hw + 0.018)), (0.515, side * (hw + 0.008))], 48, false);
            b.lathe(&[(0.3, side * (hw - 0.004)), (0.312, side * (hw + 0.004)), (0.33, side * (hw + 0.0))], 48, false);
        }
        // the maker's lettering, raised on both walls: brand and size large, the small print under it
        for side in [-1.0f32, 1.0] {
            b.mat(L_DECALS, M_RUBBER, rgb(0.045, 0.045, 0.047), 0.0);
            let (su, so) = (b.uv_scale, b.uv_off);
            b.uv_scale = 1.0;
            b.uv_off = Vec2::ZERO;
            b.grid(
                96,
                1,
                side < 0.0,
                |u, v| {
                    let a = u * std::f32::consts::TAU;
                    let rr = lerp(0.418, 0.348, v);
                    Vec3::new(a.cos() * rr, side * (hw - 0.012 + (rr - 0.32) * 0.26 + 0.0018), a.sin() * rr)
                },
                |u, v| Vec2::new(side * u * 3.0, v * decal::TYRE_V),
            );
            b.uv_scale = su;
            b.uv_off = so;
        }
        // valve stem through the rim, with its cap
        steel(b, 0.35, 0.4);
        b.cyl(Vec3::new(0.25, hw - 0.075, 0.0), Vec3::new(0.268, hw - 0.022, 0.0), 0.006, 0.005, 6, false, true);
        b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.6);
        b.cyl(Vec3::new(0.268, hw - 0.022, 0.0), Vec3::new(0.273, hw - 0.008, 0.0), 0.0075, 0.0065, 6, false, true);
        // rim: the barrel with its two flanges; the outer one is a split lock ring sprung into its groove
        let rim_col = rgb(0.105, 0.115, 0.105);
        b.mat(L_PAINT, M_PAINT, rim_col, 0.5);
        let rim = [
            (0.282, -hw + 0.035),
            (0.262, -hw + 0.055),
            (0.248, -hw + 0.13),
            (0.248, hw - 0.11),
            (0.256, hw - 0.06),
            (0.262, hw - 0.04),
            (0.262, hw - 0.022),
            (0.247, hw - 0.022),
        ];
        b.lathe(&rim, 48, false);
        b.mat(L_PAINT, M_PAINT, rgb(0.15, 0.155, 0.14), 0.55);
        b.lathe(&[(0.262, hw - 0.04), (0.28, hw - 0.034), (0.288, hw - 0.02), (0.284, hw - 0.008), (0.272, hw - 0.004), (0.263, hw - 0.012), (0.2615, hw - 0.022)], 48, false);
        // (the gap where the ring's two ends meet)
        b.mat(L_WHITE, M_DEFAULT, rgb(0.01, 0.01, 0.01), 0.9);
        b.with(Mat4::from_rotation_y(2.1), |b| b.boxx(Vec3::new(0.275, hw - 0.012, 0.0), Vec3::new(0.014, 0.011, 0.0035)));
        // the disc: pressed steel dished deep into the rim, six hand holes through it. Built ring by ring so
        // that the holes are really open: the brake drum shows through them.
        {
            let disc_y = |r: f32| hw - 0.022 - 0.088 * smoothstep(0.247, 0.15, r);
            let (na, hole_r, hole_ha, hole_hw, nh) = (192usize, 0.2f32, 0.034f32, 0.0185f32, 6usize);
            let rings: Vec<f32> = {
                let mut v = vec![0.247f32, 0.238, 0.229];
                let mut r = 0.2225f32;
                while r > 0.1765 {
                    v.push(r);
                    r -= 0.0058;
                }
                v.extend_from_slice(&[0.168, 0.158, 0.146, 0.132, 0.1]);
                v
            };
            // distance to the nearest hole (a slot with round ends), measured in metres along the disc
            let hole_sd = |ang: f32, r: f32| -> (f32, Vec2) {
                let seg = TAU / nh as f32;
                let da = (ang + seg * 0.5).rem_euclid(seg) - seg * 0.5;
                let s = da * hole_r;
                let q = Vec2::new(s.abs() - hole_ha, r - hole_r);
                let qq = Vec2::new(q.x.max(0.0), q.y);
                let l = qq.length().max(1e-6);
                (l - hole_hw, Vec2::new(qq.x / l * s.signum(), qq.y / l))
            };
            b.mat(L_PAINT, M_PAINT, rim_col, 0.5);
            let base = b.mesh.verts.len() as u32;
            let nr = rings.len();
            let mut open = vec![false; nr * na];
            for (j, r0) in rings.iter().enumerate() {
                for i in 0..=na {
                    let mut ang = i as f32 / na as f32 * TAU;
                    let mut r = *r0;
                    let (d, g) = hole_sd(ang, r);
                    if d.abs() < 0.0034 {
                        ang -= g.x * d / hole_r;
                        r -= g.y * d;
                    }
                    let e = 0.002;
                    let slope = (disc_y(r + e) - disc_y(r - e)) / (2.0 * e);
                    let (sn, cs) = ang.sin_cos();
                    let n = Vec3::new(-slope * cs, 1.0, -slope * sn).normalize();
                    b.v(Vec3::new(cs * r, disc_y(r), sn * r), n, Vec2::new(ang * 0.2, r));
                }
                if j + 1 < nr {
                    for i in 0..na {
                        let (am, rm) = ((i as f32 + 0.5) / na as f32 * TAU, (r0 + rings[j + 1]) * 0.5);
                        open[j * na + i] = hole_sd(am, rm).0 < 0.0;
                    }
                }
            }
            let w = na as u32 + 1;
            for j in 0..nr as u32 - 1 {
                for i in 0..na as u32 {
                    if !open[j as usize * na + i as usize] {
                        let a = base + j * w + i;
                        b.quad_idx(a, a + w, a + w + 1, a + 1);
                    }
                }
            }
            // the pressed lip round every hole
            b.mat(L_PAINT, M_PAINT, rgb(0.085, 0.09, 0.085), 0.6);
            for k in 0..nh {
                let a0 = k as f32 / nh as f32 * TAU;
                let n = 26;
                let path: Vec<Vec3> = (0..=n)
                    .map(|i| {
                        let t = i as f32 / n as f32 * TAU;
                        // a stadium: two half circles joined by straights
                        let (cx, th) = if t < PI { (hole_ha, t - FRAC_PI_2) } else { (-hole_ha, t - FRAC_PI_2) };
                        let (s, dr) = (cx + th.cos() * hole_hw, th.sin() * hole_hw);
                        let (ang, r) = (a0 + s / hole_r, hole_r + dr);
                        Vec3::new(ang.cos() * r, disc_y(r) - 0.003, ang.sin() * r)
                    })
                    .collect();
                let mut path = path;
                path.push(path[0]);
                b.tube(&path, &|_| 0.0048, 3, false);
            }
        }
        // the brake drum behind the disc, rusty and dusted with lining
        b.mat(L_RUST, M_DEFAULT, rgb(0.075, 0.062, 0.055), 0.85);
        b.lathe(&[(0.225, -hw + 0.11), (0.225, hw - 0.125), (0.19, hw - 0.118), (0.09, hw - 0.118)], 24, false);
        dark(b);
        b.lathe(&[(0.0, -hw + 0.11), (0.248, -hw + 0.11)], 16, true);
        // the hub: a flange the disc bolts to, the planetary reduction under a bolted cover, a filler plug
        let hub_col = rgb(0.13, 0.062, 0.045);
        b.mat(L_PAINT, M_PAINT, hub_col, 0.55);
        b.lathe(
            &[(0.1, hw - 0.112), (0.1, hw - 0.05), (0.104, hw - 0.046), (0.104, hw - 0.026), (0.1, hw - 0.02), (0.073, hw - 0.02), (0.064, hw - 0.012), (0.056, hw + 0.014), (0.048, hw + 0.022), (0.02, hw + 0.027), (0.0, hw + 0.027)],
            20,
            false,
        );
        // (a machined joint face between the cover and the hub)
        steel(b, 0.3, 0.45);
        b.cyl(Vec3::new(0.0, hw - 0.05, 0.0), Vec3::new(0.0, hw - 0.046, 0.0), 0.1055, 0.1055, 20, false, false);
        b.detail = 1;
        // wheel nuts on their studs: ten, on the flat of the nave
        for k in 0..10 {
            let a = (k as f32 + 0.5) / 10.0 * TAU;
            let (x, z) = (a.cos() * 0.128, a.sin() * 0.128);
            let y0 = hw - 0.11;
            b.mat(L_WHITE, M_METAL, rgb(0.34, 0.31, 0.28), 0.42);
            b.with(Mat4::from_translation(Vec3::new(x, y0, z)) * Mat4::from_rotation_y(-a), |b| {
                b.cyl(Vec3::ZERO, Vec3::new(0.0, 0.004, 0.0), 0.021, 0.021, 12, false, true);
                b.cyl(Vec3::new(0.0, 0.004, 0.0), Vec3::new(0.0, 0.024, 0.0), 0.017, 0.0155, 6, false, true);
                b.cyl(Vec3::new(0.0, 0.024, 0.0), Vec3::new(0.0, 0.036, 0.0), 0.0085, 0.008, 8, false, true);
            });
        }
        // cover bolts, the filler plug with its square head, the drain plug on the rim of the cover
        for k in 0..8 {
            let a = k as f32 / 8.0 * TAU;
            b.mat(L_WHITE, M_METAL, rgb(0.4, 0.38, 0.35), 0.4);
            b.with(Mat4::from_translation(Vec3::new(a.cos() * 0.087, hw - 0.021, a.sin() * 0.087)) * Mat4::from_rotation_y(-a), |b| {
                b.cyl(Vec3::ZERO, Vec3::new(0.0, 0.009, 0.0), 0.0095, 0.0088, 6, false, true);
            });
        }
        b.mat(L_WHITE, M_METAL, rgb(0.42, 0.4, 0.37), 0.4);
        b.cyl(Vec3::new(0.0, hw + 0.026, 0.0), Vec3::new(0.0, hw + 0.031, 0.0), 0.02, 0.02, 12, false, true);
        b.cyl(Vec3::new(0.0, hw + 0.031, 0.0), Vec3::new(0.0, hw + 0.041, 0.0), 0.0105, 0.0105, 4, false, true);
        b.with(Mat4::from_rotation_y(0.9), |b| b.cyl(Vec3::new(0.0605, hw - 0.002, 0.0), Vec3::new(0.071, hw + 0.002, 0.0), 0.008, 0.008, 6, false, true));
        b.detail = 2;
    });
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}

// ------------------------------------------------------------------------------------------------ running gear
/// Solid axle, axis along Z, centred at origin. The front axle carries its leaf springs.
pub fn axle(front: bool) -> ModelDesc {
    use std::f32::consts::{FRAC_PI_2, PI, TAU};
    let mut b = MeshBuilder::new();
    let t = TRACK_HALF - WHEEL_W * 0.5 - 0.02;
    // cast and forged iron under years of oil and road dirt
    let cast = |b: &mut MeshBuilder| {
        b.mat(L_WHITE, M_DEFAULT, rgb(0.05, 0.048, 0.045), 0.62);
    };
    let bolt = |b: &mut MeshBuilder| {
        b.mat(L_WHITE, M_METAL, rgb(0.32, 0.31, 0.3), 0.45);
    };
    cast(&mut b);
    // axle tubes pressed into the centre casting, stepped down towards the hubs
    for s in [-1.0f32, 1.0] {
        b.with(Mat4::from_rotation_x(s * FRAC_PI_2), |b| {
            b.lathe(&[(0.102, 0.0), (0.102, 0.52), (0.086, 0.57), (0.086, t - 0.22), (0.1, t - 0.2), (0.1, t - 0.03)], 16, false);
        });
    }
    // the banjo: a flanged housing with a domed cover behind and the pinion nose in front
    let dz = 0.12;
    let hm = Mat4::from_translation(Vec3::new(0.0, -0.005, dz)) * Mat4::from_rotation_y(if front { PI } else { 0.0 }) * Mat4::from_rotation_z(-FRAC_PI_2);
    b.with(hm, |b| {
        b.lathe(
            &[
                (0.0, -0.205), (0.07, -0.2), (0.13, -0.18), (0.175, -0.145), (0.2, -0.105), (0.206, -0.088), (0.242, -0.088), (0.242, -0.064), (0.216, -0.062), (0.228, 0.0), (0.216, 0.062), (0.242, 0.064),
                (0.242, 0.088), (0.2, 0.094), (0.17, 0.145), (0.126, 0.225), (0.106, 0.29), (0.106, 0.33), (0.122, 0.335), (0.122, 0.36), (0.082, 0.365), (0.082, 0.4), (0.0, 0.4),
            ],
            28,
            false,
        );
        // stiffening webs on the cover, cast in
        for k in 0..6 {
            let a = k as f32 / 6.0 * TAU + 0.3;
            b.with(Mat4::from_rotation_y(a), |b| b.rbox(Vec3::new(0.115, -0.165, 0.0), Vec3::new(0.075, 0.03, 0.009), 0.006));
        }
        bolt(b);
        // a ring of bolts through each flange, the filler plug, the drain plug, the breather
        for k in 0..14 {
            let a = (k as f32 + 0.5) / 14.0 * TAU;
            let (c, sn) = (a.cos() * 0.229, a.sin() * 0.229);
            b.cyl(Vec3::new(c, -0.064, sn), Vec3::new(c, -0.1, sn), 0.011, 0.011, 6, false, true);
            b.cyl(Vec3::new(c, 0.064, sn), Vec3::new(c, 0.1, sn), 0.011, 0.011, 6, false, true);
        }
        b.cyl(Vec3::new(0.0, -0.2, 0.07), Vec3::new(0.0, -0.225, 0.07), 0.02, 0.018, 6, false, true);
        b.cyl(Vec3::new(-0.2, 0.0, 0.0), Vec3::new(-0.235, 0.0, 0.0), 0.018, 0.016, 6, false, true);
        b.cyl(Vec3::new(0.2, -0.02, 0.0), Vec3::new(0.26, -0.02, 0.0), 0.012, 0.012, 6, false, true);
        b.cyl(Vec3::new(0.26, -0.02, 0.0), Vec3::new(0.275, -0.02, 0.0), 0.02, 0.02, 8, true, true);
        // the companion flange the prop shaft bolts to
        b.cyl(Vec3::new(0.0, 0.4, 0.0), Vec3::new(0.0, 0.418, 0.0), 0.085, 0.085, 12, true, true);
        for k in 0..4 {
            let a = k as f32 / 4.0 * TAU + 0.78;
            b.cyl(Vec3::new(a.cos() * 0.062, 0.385, a.sin() * 0.062), Vec3::new(a.cos() * 0.062, 0.43, a.sin() * 0.062), 0.01, 0.01, 6, true, true);
        }
    });
    cast(&mut b);
    // webs from the housing out along the tubes, top and bottom
    for s in [-1.0f32, 1.0] {
        for up in [-1.0f32, 1.0] {
            b.with(Mat4::from_translation(Vec3::new(0.0, up * 0.125, dz + s * 0.3)) * Mat4::from_rotation_x(-s * up * 0.33), |b| b.rbox(Vec3::ZERO, Vec3::new(0.012, 0.03, 0.13), 0.008));
        }
    }
    for s in [-1.0f32, 1.0] {
        // brake: backing plate, drum with its cooling ribs
        cast(&mut b);
        b.cyl(Vec3::new(0.0, 0.0, s * (t - 0.045)), Vec3::new(0.0, 0.0, s * (t - 0.03)), 0.245, 0.245, 24, true, true);
        b.with(Mat4::from_rotation_x(s * FRAC_PI_2), |b| {
            b.lathe(&[(0.215, t - 0.03), (0.234, t - 0.02), (0.234, t + 0.02), (0.226, t + 0.025), (0.226, t + 0.04), (0.234, t + 0.045), (0.234, t + 0.1), (0.2, t + 0.12), (0.12, t + 0.12)], 24, false);
        });
        // the air chamber on its bracket, push rod and slack adjuster, and the hose up to the frame
        let dir = if front { -1.0 } else { 1.0 };
        let c = Vec3::new(dir * 0.2, 0.13, s * (t - 0.16));
        b.rbox(Vec3::new(dir * 0.1, 0.1, s * (t - 0.16)), Vec3::new(0.09, 0.012, 0.04), 0.006);
        b.mat(L_PAINT, M_PAINT, rgb(0.07, 0.07, 0.07), 0.5);
        b.cyl(c + Vec3::new(-0.05, 0.0, 0.0), c + Vec3::new(0.05, 0.0, 0.0), 0.075, 0.075, 14, true, true);
        bolt(&mut b);
        b.cyl(c + Vec3::new(-0.006, 0.0, 0.0), c + Vec3::new(0.006, 0.0, 0.0), 0.081, 0.081, 14, true, true);
        b.cyl(c + Vec3::new(-dir * 0.05, 0.0, 0.0), Vec3::new(dir * 0.03, 0.12, s * (t - 0.16)), 0.009, 0.009, 6, false, false);
        b.rbox(Vec3::new(dir * 0.03, 0.07, s * (t - 0.16)), Vec3::new(0.012, 0.06, 0.008), 0.005);
        b.cyl(Vec3::new(dir * 0.03, 0.01, s * (t - 0.2)), Vec3::new(dir * 0.03, 0.01, s * (t - 0.05)), 0.016, 0.016, 8, true, true);
        b.mat(L_RUBBER, M_RUBBER, rgb(0.04, 0.04, 0.04), 0.0);
        b.tube(&[c + Vec3::new(dir * 0.05, 0.03, 0.0), c + Vec3::new(dir * 0.1, 0.12, -s * 0.03), c + Vec3::new(dir * 0.06, 0.26, -s * 0.12), c + Vec3::new(0.0, 0.34, -s * 0.2)], &|_| 0.011, 6, false);
        if front {
            // the closed steering knuckle: a ball in a cup, with its felt seal ring
            cast(&mut b);
            b.ellipsoid(Vec3::new(0.0, 0.0, s * (t - 0.12)), Vec3::splat(0.14), 10, 8, |_| 0.0);
            bolt(&mut b);
            b.cyl(Vec3::new(0.0, 0.0, s * (t - 0.2)), Vec3::new(0.0, 0.0, s * (t - 0.185)), 0.125, 0.125, 16, false, false);
            b.cyl(Vec3::new(0.0, 0.13, s * (t - 0.12)), Vec3::new(0.0, 0.17, s * (t - 0.12)), 0.03, 0.03, 8, false, true);
            // steering arm
            cast(&mut b);
            b.rbox(Vec3::new(-0.13, -0.03, s * (t - 0.1)), Vec3::new(0.13, 0.016, 0.022), 0.008);
        }
    }
    if front {
        for s in [-1.0f32, 1.0] {
            let z = s * 0.47;
            for leaf in 0..8 {
                let half = 0.74 - leaf as f32 * 0.075;
                let y0 = 0.1 + leaf as f32 * 0.013;
                steel(&mut b, 0.08, 0.5);
                for flip in [false, true] {
                    b.grid(
                        8,
                        1,
                        flip,
                        |u, v| {
                            let x = (u * 2.0 - 1.0) * half;
                            Vec3::new(x, y0 + 0.11 * (x / 0.74).powi(2) - if flip { 0.012 } else { 0.0 }, z + (v - 0.5) * 0.08)
                        },
                        |u, v| Vec2::new(u * half * 2.0, v * 0.08),
                    );
                }
            }
            cast(&mut b);
            b.rbox(Vec3::new(0.0, 0.085, z), Vec3::new(0.08, 0.028, 0.055), 0.008);
            b.rbox(Vec3::new(0.0, 0.215, z), Vec3::new(0.07, 0.014, 0.06), 0.004);
            // leaf clips
            for x in [-0.36f32, 0.36] {
                b.rbox(Vec3::new(x, 0.16 + 0.11 * (x / 0.74).powi(2), z), Vec3::new(0.014, 0.05, 0.048), 0.004);
            }
            bolt(&mut b);
            for dx in [-0.05f32, 0.05] {
                for dz2 in [-0.05f32, 0.05] {
                    b.cyl(Vec3::new(dx, -0.11, z + dz2), Vec3::new(dx, 0.24, z + dz2), 0.009, 0.009, 5, false, true);
                    b.cyl(Vec3::new(dx, -0.11, z + dz2), Vec3::new(dx, -0.09, z + dz2), 0.016, 0.016, 6, true, true);
                }
            }
        }
        // tie rod with its ball joints
        steel(&mut b, 0.12, 0.5);
        b.cyl(Vec3::new(-0.24, -0.03, -t + 0.08), Vec3::new(-0.24, -0.03, t - 0.08), 0.018, 0.018, 8, true, true);
        for s in [-1.0f32, 1.0] {
            b.cyl(Vec3::new(-0.24, -0.06, s * (t - 0.1)), Vec3::new(-0.24, 0.0, s * (t - 0.1)), 0.026, 0.022, 8, true, true);
        }
    } else {
        // spring seats on top of the bogie axles, with the U-bolts that hold them
        for s in [-1.0f32, 1.0] {
            cast(&mut b);
            b.rbox(Vec3::new(0.0, 0.1, s * 0.47), Vec3::new(0.09, 0.035, 0.07), 0.01);
            bolt(&mut b);
            for dx in [-0.06f32, 0.06] {
                for dz2 in [-0.055f32, 0.055] {
                    b.cyl(Vec3::new(dx, -0.11, s * 0.47 + dz2), Vec3::new(dx, 0.15, s * 0.47 + dz2), 0.009, 0.009, 5, false, true);
                }
            }
        }
        // the torque rod's bracket on top of the housing
        cast(&mut b);
        b.rbox(Vec3::new(0.0, 0.2, dz), Vec3::new(0.05, 0.035, 0.045), 0.01);
        bolt(&mut b);
        b.cyl(Vec3::new(0.0, 0.21, dz - 0.07), Vec3::new(0.0, 0.21, dz + 0.07), 0.022, 0.022, 8, true, true);
    }
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}

/// Balance spring of the rear bogie: an inverted leaf pack pivoting at its centre (origin).
pub fn bogie_spring() -> ModelDesc {
    let mut b = MeshBuilder::new();
    for leaf in 0..9 {
        let half = 0.7 - leaf as f32 * 0.065;
        let y0 = -0.02 + leaf as f32 * 0.013;
        steel(&mut b, 0.08, 0.5);
        for flip in [false, true] {
            b.grid(
                8,
                1,
                flip,
                |u, v| {
                    let x = (u * 2.0 - 1.0) * half;
                    Vec3::new(x, y0 - 0.09 * (x / 0.7).powi(2) - if flip { 0.012 } else { 0.0 }, (v - 0.5) * 0.09)
                },
                |u, v| Vec2::new(u * half * 2.0, v * 0.09),
            );
        }
    }
    dark(&mut b);
    b.rbox(Vec3::new(0.0, 0.05, 0.0), Vec3::new(0.11, 0.09, 0.07), 0.015);
    b.cyl(Vec3::new(0.0, 0.0, -0.1), Vec3::new(0.0, 0.0, 0.1), 0.06, 0.06, 10, true, true);
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}

/// Unit-length prop shaft along +X (scaled per frame): a tube between two universal joints, with the
/// splined slip joint at the gearbox end.
pub fn shaft() -> ModelDesc {
    use std::f32::consts::TAU;
    let mut b = MeshBuilder::new();
    steel(&mut b, 0.09, 0.5);
    // tube, the welds at its ends, a balance weight tacked on
    b.cyl(Vec3::new(0.2, 0.0, 0.0), Vec3::new(0.9, 0.0, 0.0), 0.044, 0.044, 14, false, false);
    for x in [0.2f32, 0.9] {
        b.cyl(Vec3::new(x - 0.008, 0.0, 0.0), Vec3::new(x + 0.008, 0.0, 0.0), 0.05, 0.05, 14, true, true);
    }
    b.rbox(Vec3::new(0.62, 0.045, 0.0), Vec3::new(0.03, 0.004, 0.018), 0.002);
    // slip joint: the splined sleeve and its dust cap
    b.cyl(Vec3::new(0.085, 0.0, 0.0), Vec3::new(0.2, 0.0, 0.0), 0.056, 0.05, 14, true, false);
    b.cyl(Vec3::new(0.13, 0.0, 0.0), Vec3::new(0.15, 0.0, 0.0), 0.062, 0.062, 14, true, true);
    b.cyl(Vec3::new(0.9, 0.0, 0.0), Vec3::new(0.925, 0.0, 0.0), 0.044, 0.05, 14, false, true);
    // a universal joint at each end: two yokes at right angles round a cross with four bearing caps
    for (x, sg) in [(0.045f32, 1.0f32), (0.955, -1.0)] {
        steel(&mut b, 0.09, 0.5);
        // the shaft's yoke: two ears reaching to the cross
        for e in [-1.0f32, 1.0] {
            b.rbox(Vec3::new(x + sg * 0.02, e * 0.05, 0.0), Vec3::new(0.035, 0.014, 0.03), 0.008);
        }
        b.cyl(Vec3::new(x + sg * 0.035, 0.0, 0.0), Vec3::new(x + sg * 0.055, 0.0, 0.0), 0.058, 0.05, 12, true, true);
        // the flange yoke on the other side, turned a quarter
        for e in [-1.0f32, 1.0] {
            b.rbox(Vec3::new(x - sg * 0.018, 0.0, e * 0.05), Vec3::new(0.03, 0.03, 0.014), 0.008);
        }
        b.cyl(Vec3::new(x - sg * 0.045, 0.0, 0.0), Vec3::new(x - sg * 0.033, 0.0, 0.0), 0.075, 0.075, 14, true, true);
        steel(&mut b, 0.3, 0.4);
        for k in 0..4 {
            let a = k as f32 / 4.0 * TAU + 0.78;
            b.cyl(Vec3::new(x - sg * 0.05, a.cos() * 0.055, a.sin() * 0.055), Vec3::new(x - sg * 0.02, a.cos() * 0.055, a.sin() * 0.055), 0.008, 0.008, 6, true, true);
        }
        // the cross and its caps
        b.cyl(Vec3::new(x, -0.068, 0.0), Vec3::new(x, 0.068, 0.0), 0.02, 0.02, 8, true, true);
        b.cyl(Vec3::new(x, 0.0, -0.068), Vec3::new(x, 0.0, 0.068), 0.02, 0.02, 8, true, true);
        b.ellipsoid(Vec3::new(x, 0.0, 0.0), Vec3::splat(0.03), 6, 4, |_| 0.0);
    }
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}

/// Unit-length shock absorber along +Y (scaled per frame).
pub fn shock() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_PAINT, M_PAINT, rgb(0.05, 0.05, 0.05), 0.4);
    b.cyl(Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.58, 0.0), 0.04, 0.04, 8, true, true);
    steel(&mut b, 0.55, 0.25);
    b.cyl(Vec3::new(0.0, 0.55, 0.0), Vec3::new(0.0, 1.0, 0.0), 0.016, 0.016, 6, false, true);
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}

/// Steering wheel: rim in the local XZ plane, axis +Y, hub at the origin.
pub fn steering_wheel() -> ModelDesc {
    use std::f32::consts::TAU;
    let mut b = MeshBuilder::new();
    // black bakelite rim, moulded with finger ridges all the way round
    b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.028, 0.026), 0.26);
    let r = 0.25;
    const N: usize = 144;
    let ring: Vec<Vec3> = (0..=N).map(|i| {
        let a = i as f32 / N as f32 * TAU;
        Vec3::new(a.cos() * r, 0.0, a.sin() * r)
    }).collect();
    b.tube(&ring, &|i| 0.0165 + 0.0013 * (i as f32 / N as f32 * TAU * 36.0).cos(), 14, false);
    // three spokes dishing down to the hub, thickening as they go
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + std::f32::consts::FRAC_PI_2;
        let d = Vec3::new(a.cos(), 0.0, a.sin());
        let path: Vec<Vec3> = (0..=6).map(|i| {
            let t = i as f32 / 6.0;
            d * lerp(r, 0.035, t) + Vec3::Y * (-0.058 * smoothstep(0.0, 1.0, t))
        }).collect();
        b.tube(&path, &|i| lerp(0.0105, 0.019, (i as f32 / 6.0).powf(1.5)), 12, false);
    }
    // hub: a turned boss with a domed cover
    b.with(Mat4::IDENTITY, |b| {
        b.lathe(&[(0.034, -0.12), (0.06, -0.085), (0.066, -0.06), (0.064, -0.04), (0.054, -0.026), (0.044, -0.02)], 32, false);
    });
    // chrome horn ring and the button in the middle of it
    steel(&mut b, 0.8, 0.12);
    let hr: Vec<Vec3> = (0..=40).map(|i| {
        let a = i as f32 / 40.0 * TAU;
        Vec3::new(a.cos() * 0.044, -0.02, a.sin() * 0.044)
    }).collect();
    b.tube(&hr, &|_| 0.0045, 8, false);
    b.mat(L_WHITE, M_DEFAULT, rgb(0.17, 0.028, 0.022), 0.3);
    b.lathe(&[(0.041, -0.021), (0.037, -0.013), (0.026, -0.008), (0.013, -0.0055), (0.0, -0.005)], 32, false);
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}

/// Gauge needle: pivots about local X at the origin, points along +Y.
pub fn needle() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_WHITE, M_EMISSIVE, rgb(0.9, 0.25, 0.08), 0.4);
    b.boxx(Vec3::new(-0.004, 0.022, 0.0), Vec3::new(0.002, 0.034, 0.0035));
    b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.4);
    b.cyl(Vec3::new(-0.008, 0.0, 0.0), Vec3::new(0.0, 0.0, 0.0), 0.009, 0.009, 8, true, false);
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}

// ------------------------------------------------------------------------------------------------ body
#[derive(Clone, Copy)]
struct Lvl {
    y: f32,
    xf: f32,
    xb: f32,
    w: f32,
    r: f32,
}

fn lvl_at(keys: &[Lvl], y: f32) -> Lvl {
    for k in keys.windows(2) {
        if y <= k[1].y {
            let t = saturate((y - k[0].y) / (k[1].y - k[0].y));
            return Lvl { y, xf: lerp(k[0].xf, k[1].xf, t), xb: lerp(k[0].xb, k[1].xb, t), w: lerp(k[0].w, k[1].w, t), r: lerp(k[0].r, k[1].r, t) };
        }
    }
    *keys.last().unwrap()
}

/// Perimeter point of a rounded-rectangle cab section. Segments: 0 rear-right half, 1 RR corner,
/// 2 right side, 3 FR corner, 4 front, 5 FL corner, 6 left side, 7 RL corner, 8 rear-left half.
fn cab_point(l: &Lvl, seg: u8, t: f32) -> Vec3 {
    let (xf, xb, w, r) = (l.xf, l.xb, l.w, l.r);
    let arc = |cx: f32, cz: f32, a0: f32, t: f32| -> Vec3 {
        let a = a0 - t * std::f32::consts::FRAC_PI_2;
        Vec3::new(cx + a.cos() * r, l.y, cz + a.sin() * r)
    };
    match seg {
        0 => Vec3::new(xb, l.y, lerp(0.0, w - r, t)),
        1 => arc(xb + r, w - r, std::f32::consts::PI, t),
        2 => Vec3::new(lerp(xb + r, xf - r, t), l.y, w),
        3 => arc(xf - r, w - r, std::f32::consts::FRAC_PI_2, t),
        4 => Vec3::new(xf, l.y, lerp(w - r, -(w - r), t)),
        5 => arc(xf - r, -(w - r), 0.0, t),
        6 => Vec3::new(lerp(xf - r, xb + r, t), l.y, -w),
        7 => arc(xb + r, -(w - r), -std::f32::consts::FRAC_PI_2, t),
        _ => Vec3::new(xb, l.y, lerp(-(w - r), 0.0, t)),
    }
}

/// Body (opaque) and its glass. Glass vertices carry the pane id in `params[3]`.
pub fn body() -> (ModelDesc, Mesh) {
    let mut b = MeshBuilder::new();
    let mut g = MeshBuilder::new();
    build_frame(&mut b, &mut g);
    build_hood(&mut b, &mut g);
    build_cab(&mut b, &mut g);
    build_interior(&mut b);
    build_bed(&mut b);
    // spare wheel upright behind the cab
    let w = wheel();
    b.append(&w.opaque, translate(-0.72, 1.3, 0.1) * Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2));
    let (mut body, mut glass) = (b.finish(), g.finish());
    knocks(&mut body);
    knocks(&mut glass);
    (ModelDesc { opaque: body, cutout: Mesh::default() }, glass)
}

/// Lay the texture's grain (its v axis) along axis `long` on every face of the vertices from `start` on.
fn grain_along(mesh: &mut Mesh, start: usize, long: usize, scale: f32, off: Vec2) {
    for v in &mut mesh.verts[start..] {
        let n = Vec3::from(v.nrm).abs();
        let na = if n.x > n.y && n.x > n.z { 0 } else if n.y > n.z { 1 } else { 2 };
        let across = if na == long { 1 } else { 3 - long - na };
        v.uv = [v.pos[across] * scale + off.x, v.pos[long] * scale + off.y];
    }
}

/// No truck that has worked is straight: panels wave a little, and there are dents where it has met a
/// tree, a gatepost, a dropped log. Applied alike to the body and its glass, so the panes stay in their frames.
/// Each dent: centre, radius, depth, the way the metal was pushed.
fn knocks(mesh: &mut Mesh) {
    const DENTS: [([f32; 3], f32, f32, [f32; 3]); 12] = [
        ([2.55, 1.22, 1.02], 0.3, 0.022, [0.0, -0.7, -0.7]),
        ([2.75, 1.3, -0.95], 0.22, 0.014, [0.0, -0.8, 0.6]),
        ([2.2, 1.6, 0.25], 0.35, 0.01, [0.0, -1.0, 0.0]),
        ([0.45, 1.05, 1.03], 0.34, 0.016, [0.0, 0.0, -1.0]),
        ([0.9, 1.35, -1.03], 0.26, 0.012, [0.0, 0.0, 1.0]),
        ([0.4, 2.36, -0.35], 0.4, 0.014, [0.0, -1.0, 0.0]),
        ([-2.3, 1.42, 1.22], 0.5, 0.024, [0.0, 0.0, -1.0]),
        ([-3.2, 1.2, -1.22], 0.42, 0.02, [0.0, 0.0, 1.0]),
        ([-3.95, 1.35, 0.35], 0.5, 0.026, [1.0, 0.0, 0.0]),
        ([3.5, 0.72, 0.85], 0.38, 0.03, [-1.0, 0.1, 0.0]),
        ([3.45, 0.55, -0.5], 0.3, 0.018, [-1.0, 0.0, 0.0]),
        ([-2.2, 0.84, -1.3], 0.35, 0.03, [0.0, -1.0, 0.3]),
    ];
    for v in &mut mesh.verts {
        // (lettering stays where it was put: a board has few vertices and would not follow its stencil)
        if v.params[0] == L_DECALS {
            continue;
        }
        let p = Vec3::from(v.pos);
        let mut n = Vec3::from(v.nrm);
        let mut q = p;
        // a slow wave through every panel: a few millimetres, enough to break a ruled line
        let wave = Vec3::new((p.y * 2.3 + p.z * 1.7).sin() * (p.x * 0.9 + 1.0).cos(), (p.x * 1.9 + p.z * 2.9).sin() * 0.7, (p.x * 2.6 + p.y * 3.1).sin() * (p.y * 1.3).cos()) * 0.004;
        q += wave * crate::util::smoothstep(0.45, 0.9, p.y);
        for (c, r, depth, dir) in DENTS {
            let d = p - Vec3::from(c);
            let t = d.length() / r;
            if t < 1.0 {
                let dir = Vec3::from(dir).normalize();
                let g = (1.0 - t * t) * (1.0 - t * t);
                q += dir * depth * g;
                // the surface turns with the dent, so the light shows it
                let grad = d.normalize_or_zero() * (-4.0 * t * (1.0 - t * t)) * depth / r;
                n = (n - grad * n.dot(dir)).normalize_or(n);
            }
        }
        v.pos = q.into();
        v.nrm = n.into();
    }
}

fn build_frame(b: &mut MeshBuilder, g: &mut MeshBuilder) {
    dark(b);
    for s in [-1.0f32, 1.0] {
        b.rbox(Vec3::new(-0.3, 0.46, s * 0.45), Vec3::new(3.6, 0.11, 0.04), 0.012);
        b.rbox(Vec3::new(-0.3, 0.56, s * 0.42), Vec3::new(3.6, 0.014, 0.07), 0.006);
        b.rbox(Vec3::new(-0.3, 0.36, s * 0.42), Vec3::new(3.6, 0.014, 0.07), 0.006);
        for dx in [-0.74f32, 0.74] {
            b.rbox(Vec3::new(AXLES_X[0] + dx, 0.3, s * 0.47), Vec3::new(0.06, 0.09, 0.05), 0.01);
        }
        // bogie trunnion bracket
        b.rbox(Vec3::new(-2.275, 0.3, s * 0.47), Vec3::new(0.16, 0.14, 0.06), 0.02);
    }
    for x in [-3.8f32, -2.275, -0.9, 0.3, 1.3, 3.1] {
        b.rbox(Vec3::new(x, 0.46, 0.0), Vec3::new(0.06, 0.09, 0.45), 0.012);
    }
    // engine underside, gearbox, transfer case
    steel(b, 0.06, 0.5);
    b.rbox(Vec3::new(2.2, 0.5, 0.0), Vec3::new(0.75, 0.3, 0.36), 0.08);
    b.rbox(Vec3::new(2.3, 0.2, 0.0), Vec3::new(0.4, 0.09, 0.24), 0.04);
    b.rbox(Vec3::new(1.2, 0.36, 0.0), Vec3::new(0.38, 0.2, 0.24), 0.07);
    b.rbox(Vec3::new(0.2, 0.22, 0.0), Vec3::new(0.3, 0.24, 0.3), 0.08);
    // fuel tanks under the cab doors, with straps and filler caps
    for s in [-1.0f32, 1.0] {
        b.mat(L_PAINT, M_PAINT, rgb(0.05, 0.055, 0.05), 0.45);
        b.cyl(Vec3::new(-0.2, 0.2, s * 0.88), Vec3::new(0.95, 0.2, s * 0.88), 0.27, 0.27, 20, true, true);
        chrome(b);
        for x in [0.05f32, 0.7] {
            b.cyl(Vec3::new(x - 0.025, 0.2, s * 0.88), Vec3::new(x + 0.025, 0.2, s * 0.88), 0.278, 0.278, 20, false, false);
        }
        b.cyl(Vec3::new(0.8, 0.44, s * 0.95), Vec3::new(0.8, 0.5, s * 0.95), 0.045, 0.045, 8, false, true);
        // air tanks behind the fuel tank
        b.mat(L_PAINT, M_PAINT, rgb(0.05, 0.055, 0.05), 0.45);
        b.cyl(Vec3::new(-1.05, 0.25, s * 0.8), Vec3::new(-0.4, 0.25, s * 0.8), 0.13, 0.13, 12, true, true);
    }
    // battery box
    b.rbox(Vec3::new(-0.7, 0.28, -0.82), Vec3::new(0.25, 0.16, 0.2), 0.02);
    // exhaust: pipe under the frame and a stack with a muffler behind the cab
    b.mat(L_RUST, M_METAL, rgb(0.5, 0.45, 0.42), 0.0);
    b.cyl(Vec3::new(1.6, 0.25, 0.3), Vec3::new(0.3, 0.2, 0.62), 0.045, 0.045, 8, false, false);
    b.cyl(Vec3::new(0.3, 0.2, 0.62), Vec3::new(-0.44, 0.5, 0.98), 0.045, 0.045, 8, false, false);
    chrome(b);
    b.cyl(Vec3::new(-0.44, 0.5, 0.98), Vec3::new(-0.44, 2.7, 0.98), 0.05, 0.05, 10, false, false);
    b.lathe_at(Vec3::new(-0.44, 0.0, 0.98), &[(0.05, 0.96), (0.1, 1.0), (0.1, 1.9), (0.05, 1.94)], 14);
    // clamps round the muffler, and the lip of the stack flared out
    for y in [1.08f32, 1.82] {
        b.cyl(Vec3::new(-0.44, y - 0.015, 0.98), Vec3::new(-0.44, y + 0.015, 0.98), 0.106, 0.106, 14, false, false);
    }
    b.cyl(Vec3::new(-0.44, 2.66, 0.98), Vec3::new(-0.44, 2.71, 0.98), 0.05, 0.062, 10, false, false);
    // heat and soot have taken the plating off the top of the stack
    b.mat(L_RUST, M_DEFAULT, rgb(0.07, 0.065, 0.06), 0.85);
    b.cyl(Vec3::new(-0.44, 2.38, 0.98), Vec3::new(-0.44, 2.662, 0.98), 0.0515, 0.0515, 10, false, false);
    b.cyl(Vec3::new(-0.44, 2.662, 0.98), Vec3::new(-0.44, 2.713, 0.98), 0.0515, 0.0635, 10, false, false);
    b.mat(L_WHITE, M_DEFAULT, rgb(0.01, 0.01, 0.01), 0.9);
    b.cyl(Vec3::new(-0.44, 2.69, 0.98), Vec3::new(-0.44, 2.7, 0.98), 0.042, 0.042, 10, false, true);
    // front bumper with tow shackles, winch drum and fairlead
    // a tubular bull bar: two rails swept back at the ends, a hoop in front of the grille
    chrome(b);
    for (y, r) in [(0.33f32, 0.058f32), (0.57, 0.05)] {
        let rail: Vec<Vec3> = [(3.4f32, 1.25f32), (3.47, 1.21), (3.56, 1.06), (3.61, 0.7), (3.63, 0.0), (3.61, -0.7), (3.56, -1.06), (3.47, -1.21), (3.4, -1.25)].iter().map(|p| Vec3::new(p.0, y, p.1)).collect();
        b.tube(&smooth3(&rail, 5), &|_| r, 18, true);
    }
    let hoop: Vec<Vec3> = [(3.62f32, 0.33f32, 0.52f32), (3.66, 0.8, 0.52), (3.66, 1.0, 0.5), (3.64, 1.13, 0.4), (3.63, 1.17, 0.2), (3.63, 1.17, -0.2), (3.64, 1.13, -0.4), (3.66, 1.0, -0.5), (3.66, 0.8, -0.52), (3.62, 0.33, -0.52)].iter().map(|p| Vec3::new(p.0, p.1, p.2)).collect();
    b.tube(&smooth3(&hoop, 5), &|_| 0.05, 18, false);
    for s in [-1.0f32, 1.0] {
        b.cyl(Vec3::new(3.545, 0.33, s * 1.08), Vec3::new(3.545, 0.57, s * 1.08), 0.045, 0.045, 14, false, false);
        b.cyl(Vec3::new(3.625, 0.33, s * 0.18), Vec3::new(3.625, 0.57, s * 0.18), 0.04, 0.04, 14, false, false);
        // rounded ends on the rails
        for y in [0.33f32, 0.57] {
            b.blob(Vec3::new(3.4, y, s * 1.25), Vec3::splat(if y < 0.4 { 0.06 } else { 0.052 }), 4, |_| 0.0);
        }
    }
    // skid plate under the nose, with cooling slots
    steel(b, 0.2, 0.5);
    b.with(translate(3.36, 0.14, 0.0) * Mat4::from_rotation_z(0.62), |b| {
        b.rbox(Vec3::ZERO, Vec3::new(0.3, 0.014, 0.5), 0.008);
        b.mat(L_WHITE, M_DEFAULT, rgb(0.01, 0.01, 0.01), 0.9);
        for z in [-0.26f32, -0.09, 0.09, 0.26] {
            b.boxx(Vec3::new(0.0, 0.016, z), Vec3::new(0.11, 0.002, 0.022));
        }
    });
    // round amber fog lamps between the rails: black bowl, chrome rim, domed lens
    for s in [-1.0f32, 1.0] {
        let c = Vec3::new(3.575, 0.45, s * 0.36);
        b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.4);
        b.ellipsoid(c - Vec3::X * 0.01, Vec3::new(0.07, 0.082, 0.082), 20, 12, |_| 0.0);
        b.cyl(c - Vec3::new(0.02, 0.08, 0.0), c - Vec3::new(0.02, 0.12, 0.0), 0.012, 0.012, 8, false, false);
        chrome(b);
        let rim: Vec<Vec3> = (0..=28).map(|i| {
            let a = i as f32 / 28.0 * std::f32::consts::TAU;
            c + Vec3::new(0.022, a.cos() * 0.08, a.sin() * 0.08)
        }).collect();
        b.tube(&rim, &|_| 0.0085, 8, false);
        b.mat(L_WHITE, M_DEFAULT, rgb(0.9, 0.55, 0.04), 0.07);
        b.ellipsoid(c + Vec3::X * 0.018, Vec3::new(0.022, 0.076, 0.076), 20, 10, |_| 0.0);
    }
    dark(b);
    for s in [-1.0f32, 1.0] {
        // brackets from the frame horns, inboard of the wings
        b.rbox(Vec3::new(3.33, 0.46, s * 0.45), Vec3::new(0.26, 0.08, 0.035), 0.01);
        b.rbox(Vec3::new(3.36, 0.5, s * 0.52), Vec3::new(0.22, 0.03, 0.03), 0.01);
        // forged tow hooks under the bar, on plates bolted to the frame horns; red, so they can be found in mud
        let z = s * 0.63;
        dark(b);
        b.rbox(Vec3::new(3.4, 0.2, z), Vec3::new(0.16, 0.05, 0.03), 0.01);
        b.rbox(Vec3::new(3.3, 0.33, z - s * 0.06), Vec3::new(0.06, 0.1, 0.03), 0.01);
        b.mat(L_PAINT, M_PAINT, rgb(0.42, 0.045, 0.03), 0.5);
        let hook = smooth3(&[Vec3::new(3.44, 0.2, z), Vec3::new(3.6, 0.17, z), Vec3::new(3.7, 0.12, z), Vec3::new(3.775, 0.15, z), Vec3::new(3.775, 0.215, z), Vec3::new(3.735, 0.245, z)], 4);
        let hn = hook.len();
        b.tube(&hook, &|i| lerp(0.034, 0.016, (i as f32 / (hn - 1) as f32).powf(1.5)), 8, true);
        steel(b, 0.3, 0.45);
        b.detail = 1;
        for dx in [-0.1f32, 0.02] {
            b.cyl(Vec3::new(3.4 + dx, 0.2, z + s * 0.03), Vec3::new(3.4 + dx, 0.2, z + s * 0.046), 0.018, 0.016, 6, false, true);
        }
        b.detail = 2;
        dark(b);
    }
    steel(b, 0.15, 0.4);
    b.rbox(Vec3::new(3.57, 0.4, 0.0), Vec3::new(0.035, 0.07, 0.16), 0.015);
    b.cyl(Vec3::new(3.3, 0.5, -0.3), Vec3::new(3.3, 0.5, 0.3), 0.1, 0.1, 12, true, true);
    // roof light bar: four round lamps behind stone guards
    steel(b, 0.12, 0.4);
    let bar: Vec<Vec3> = [(0.72f32, 2.3f32, 0.8f32), (0.74, 2.47, 0.78), (0.74, 2.5, 0.7), (0.74, 2.5, -0.7), (0.74, 2.47, -0.78), (0.72, 2.3, -0.8)].iter().map(|p| Vec3::new(p.0, p.1, p.2)).collect();
    b.tube(&bar, &|_| 0.022, 8, false);
    for z in [-0.57f32, -0.19, 0.19, 0.57] {
        steel(b, 0.1, 0.4);
        b.cyl(Vec3::new(0.74, 2.5, z), Vec3::new(0.74, 2.54, z), 0.02, 0.02, 6, false, false);
        b.cyl(Vec3::new(0.69, 2.635, z), Vec3::new(0.8, 2.635, z), 0.085, 0.1, 20, true, false);
        chrome(b);
        b.cyl(Vec3::new(0.795, 2.635, z), Vec3::new(0.815, 2.635, z), 0.103, 0.103, 20, false, false);
        lamp(b, g, Vec3::new(0.802, 2.635, z), 1.0, 0.094, 0.075, 0.02, M_LAMP_HEAD, rgb(0.9, 0.9, 0.88), rgb(1.0, 1.0, 1.0));
        // stone guard: three thin horizontal wires
        steel(b, 0.5, 0.35);
        for dy in [-0.045f32, 0.0, 0.045] {
            b.rbox(Vec3::new(0.828, 2.635 + dy, z), Vec3::new(0.003, 0.003, (0.1f32 * 0.1 - dy * dy).sqrt()), 0.002);
        }
    }
    dark(b);
    b.rbox(Vec3::new(3.52, 0.5, -0.62), Vec3::new(0.006, 0.066, 0.195), 0.004);
    b.decal(decal::PLATE_TRUCK, Vec3::new(3.5275, 0.5, -0.62), Vec3::new(0.0, 0.0, -0.18), Vec3::new(0.0, 0.06, 0.0), 0.45);
    // rear cross-member, hitch, tail lamps, mud flaps
    dark(b);
    b.rbox(Vec3::new(-3.92, 0.46, 0.0), Vec3::new(0.05, 0.11, 1.0), 0.015);
    steel(b, 0.1, 0.45);
    b.rbox(Vec3::new(-4.0, 0.36, 0.0), Vec3::new(0.07, 0.06, 0.06), 0.02);
    b.cyl(Vec3::new(-4.05, 0.3, 0.0), Vec3::new(-4.05, 0.46, 0.0), 0.026, 0.026, 8, true, true);
    // number plate on the cross-member with its little hooded lamp; a red reflector at each end
    b.decal(decal::PLATE_TRUCK, Vec3::new(-3.9715, 0.46, -0.42), Vec3::new(0.0, 0.0, 0.18), Vec3::new(0.0, 0.06, 0.0), 0.45);
    dark(b);
    b.rbox(Vec3::new(-3.985, 0.535, -0.42), Vec3::new(0.022, 0.012, 0.05), 0.006);
    for s in [-1.0f32, 1.0] {
        steel(b, 0.2, 0.5);
        b.cyl(Vec3::new(-3.97, 0.4, s * 0.76), Vec3::new(-3.976, 0.4, s * 0.76), 0.046, 0.046, 16, false, true);
        b.mat(L_WHITE, M_PAINT, rgb(0.7, 0.03, 0.02), 0.2);
        b.cyl(Vec3::new(-3.976, 0.4, s * 0.76), Vec3::new(-3.981, 0.4, s * 0.76), 0.038, 0.034, 16, false, true);
    }
    for s in [-1.0f32, 1.0] {
        // the lamp plate hangs from the bed's end sill, clear of the cross-member below it
        dark(b);
        b.rbox(Vec3::new(-3.955, 0.665, s * 0.9), Vec3::new(0.012, 0.064, 0.145), 0.01);
        for dz in [-0.11f32, 0.11] {
            b.rbox(Vec3::new(-3.945, 0.735, s * 0.9 + dz), Vec3::new(0.02, 0.012, 0.02), 0.004);
        }
        steel(b, 0.3, 0.45);
        for (dy, dz) in [(0.045f32, -0.13f32), (0.045, 0.13), (-0.045, -0.13), (-0.045, 0.13)] {
            b.cyl(Vec3::new(-3.967, 0.665 + dy, s * 0.9 + dz), Vec3::new(-3.975, 0.665 + dy, s * 0.9 + dz), 0.008, 0.008, 6, false, true);
        }
        // the cable to the lamps
        b.mat(L_RUBBER, M_RUBBER, rgb(0.03, 0.03, 0.03), 0.0);
        b.tube(&[Vec3::new(-3.94, 0.66, s * 0.78), Vec3::new(-3.9, 0.62, s * 0.7), Vec3::new(-3.86, 0.7, s * 0.55), Vec3::new(-3.8, 0.76, s * 0.46)], &|_| 0.008, 5, false);
        // round lamps in pressed cans: red stop and tail, amber indicator, each with its bezel
        for (zc, kind, bowl, tint) in [(0.965f32, M_LAMP_TAIL, rgb(0.9, 0.04, 0.02), rgb(0.95, 0.06, 0.03)), (0.84, M_METAL, rgb(0.95, 0.6, 0.2), rgb(1.0, 0.5, 0.05))] {
            let c = Vec3::new(-3.985, 0.665, s * zc);
            dark(b);
            b.cyl(c + Vec3::new(0.045, 0.0, 0.0), c + Vec3::new(-0.002, 0.0, 0.0), 0.05, 0.058, 16, true, false);
            chrome(b);
            b.with(Mat4::from_translation(c) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2), |b| b.lathe(&[(0.058, -0.002), (0.062, 0.006), (0.056, 0.012), (0.051, 0.006)], 16, false));
            lamp(b, g, c + Vec3::new(-0.004, 0.0, 0.0), -1.0, 0.051, 0.03, 0.012, kind, bowl, tint);
        }
        // mud flaps: thick rubber sheet hung from an angle iron, swept back by years of wind, corners rounded
        // off, the bottom edge curled; no two hang alike
        rubber(b);
        b.uv_scale = 1.4;
        let (top, bot, w0, cr) = (0.6f32, -0.2f32, 0.265f32, 0.075f32);
        let lean = 0.07 + 0.05 * s;
        for (flip, th) in [(false, 0.0f32), (true, 0.009)] {
            b.grid(
                8,
                12,
                flip != (s < 0.0),
                |u, v| {
                    let y = lerp(top, bot, v);
                    let d = y - bot;
                    let w = if d < cr { w0 - (cr - (cr * cr - (cr - d) * (cr - d)).max(0.0).sqrt()) } else { w0 };
                    let z = s * TRACK_HALF + (u - 0.5) * 2.0 * w;
                    let curl = 0.05 * ((u - 0.55) * s).max(0.0) * v * v * 3.0;
                    let x = -3.72 - lean * v * v - 0.012 * (u * 7.0 + s * 2.0).sin() * v - curl - th;
                    Vec3::new(x, y, z)
                },
                |u, v| Vec2::new(u * 0.53, v * 0.8),
            );
        }
        b.uv_scale = 1.0;
        // angle iron and the strip that clamps the rubber to it
        steel(b, 0.12, 0.55);
        b.rbox(Vec3::new(-3.715, 0.615, s * TRACK_HALF), Vec3::new(0.028, 0.012, 0.285), 0.004);
        b.rbox(Vec3::new(-3.735, 0.565, s * TRACK_HALF), Vec3::new(0.004, 0.03, 0.27), 0.003);
        b.rbox(Vec3::new(-3.71, 0.7, s * (TRACK_HALF - 0.2)), Vec3::new(0.02, 0.09, 0.008), 0.004);
        b.rbox(Vec3::new(-3.71, 0.7, s * (TRACK_HALF + 0.2)), Vec3::new(0.02, 0.09, 0.008), 0.004);
        steel(b, 0.35, 0.4);
        for k in 0..5 {
            let z = s * TRACK_HALF + (k as f32 - 2.0) * 0.115;
            b.cyl(Vec3::new(-3.74, 0.565, z), Vec3::new(-3.75, 0.565, z), 0.011, 0.011, 6, false, true);
        }
    }
}

/// The V8 diesel under the bonnet, with its radiator, fan and ancillaries.
fn build_engine(b: &mut MeshBuilder) {
    use std::f32::consts::{FRAC_PI_2, TAU};
    let block = |b: &mut MeshBuilder| {
        b.mat(L_PAINT, M_DEFAULT, rgb(0.2, 0.34, 0.3), 0.5);
        b.uv_scale = 0.7;
    };
    let alu = |b: &mut MeshBuilder| {
        b.mat(L_WHITE, M_METAL, rgb(0.62, 0.62, 0.6), 0.42);
    };
    let hose = |b: &mut MeshBuilder| {
        b.mat(L_RUBBER, M_RUBBER, rgb(0.05, 0.05, 0.05), 0.0);
    };
    // firewall and the floor of the engine bay
    dark(b);
    b.boxx(Vec3::new(1.3, 1.02, 0.0), Vec3::new(0.012, 0.44, 0.7));
    // crankcase, sump, flywheel housing
    block(b);
    b.rbox(Vec3::new(2.05, 0.84, 0.0), Vec3::new(0.56, 0.17, 0.24), 0.03);
    b.with(translate(1.5, 0.84, 0.0) * Mat4::from_rotation_z(FRAC_PI_2), |b| b.lathe(&[(0.0, -0.02), (0.33, -0.02), (0.33, 0.1), (0.22, 0.3), (0.16, 0.36)], 20, false));
    steel(b, 0.09, 0.5);
    b.rbox(Vec3::new(2.0, 0.6, 0.0), Vec3::new(0.46, 0.09, 0.19), 0.04);
    b.cyl(Vec3::new(1.78, 0.5, 0.0), Vec3::new(1.78, 0.52, 0.0), 0.025, 0.025, 8, true, false);
    // the two banks of four, their rocker covers, exhaust manifolds
    for s in [-1.0f32, 1.0] {
        b.with(translate(2.05, 1.02, s * 0.2) * Mat4::from_rotation_x(s * 0.75), |b| {
            block(b);
            b.rbox(Vec3::ZERO, Vec3::new(0.52, 0.16, 0.11), 0.02);
            alu(b);
            b.rbox(Vec3::new(0.0, 0.185, 0.0), Vec3::new(0.5, 0.035, 0.095), 0.025);
            steel(b, 0.3, 0.4);
            for k in 0..4 {
                let x = -0.375 + k as f32 * 0.25;
                b.cyl(Vec3::new(x, 0.21, 0.0), Vec3::new(x, 0.235, 0.0), 0.016, 0.016, 6, false, true);
                // an injector standing in each head
                b.cyl(Vec3::new(x + 0.08, 0.15, -s * 0.12), Vec3::new(x + 0.08, 0.26, -s * 0.15), 0.014, 0.012, 6, false, true);
            }
            // exhaust manifold: four stubs into a log, then down
            b.mat(L_RUST, M_DEFAULT, rgb(0.5, 0.36, 0.28), 0.8);
            for k in 0..4 {
                let x = -0.375 + k as f32 * 0.25;
                b.cyl(Vec3::new(x, 0.05, s * 0.1), Vec3::new(x, 0.02, s * 0.19), 0.03, 0.03, 8, false, false);
            }
            b.cyl(Vec3::new(-0.46, 0.02, s * 0.19), Vec3::new(0.42, 0.02, s * 0.19), 0.04, 0.04, 10, true, true);
            b.tube(&[Vec3::new(-0.44, 0.02, s * 0.19), Vec3::new(-0.56, -0.02, s * 0.2), Vec3::new(-0.64, -0.2, s * 0.16), Vec3::new(-0.68, -0.42, s * 0.12)], &|_| 0.04, 10, false);
        });
    }
    // in the vee: inlet manifold, injection pump with its eight lines
    alu(b);
    b.rbox(Vec3::new(2.0, 1.13, 0.0), Vec3::new(0.46, 0.05, 0.075), 0.03);
    block(b);
    b.rbox(Vec3::new(2.3, 1.22, 0.0), Vec3::new(0.17, 0.055, 0.06), 0.015);
    steel(b, 0.55, 0.35);
    for k in 0..8 {
        let s = if k % 2 == 0 { 1.0 } else { -1.0 };
        let x = 1.68 + (k / 2) as f32 * 0.25;
        b.tube(&[Vec3::new(2.18 + k as f32 * 0.03, 1.27, s * 0.03), Vec3::new(2.18 + k as f32 * 0.03, 1.31, s * 0.08), Vec3::new(x + 0.08, 1.3, s * 0.2), Vec3::new(x + 0.08, 1.22, s * 0.27)], &|_| 0.005, 5, false);
    }
    // air trunk from the manifold out to the cleaner beside the bonnet
    hose(b);
    b.tube(&[Vec3::new(1.72, 1.15, 0.0), Vec3::new(1.6, 1.24, 0.12), Vec3::new(1.54, 1.26, 0.4), Vec3::new(1.52, 1.22, 0.7)], &|_| 0.055, 12, false);
    // oil filters, starter, generator
    b.mat(L_PAINT, M_DEFAULT, rgb(0.5, 0.42, 0.1), 0.5);
    for x in [1.72f32, 1.86] {
        b.cyl(Vec3::new(x, 0.74, -0.33), Vec3::new(x, 0.98, -0.33), 0.055, 0.055, 12, true, true);
    }
    steel(b, 0.12, 0.45);
    b.cyl(Vec3::new(1.52, 0.68, 0.31), Vec3::new(1.86, 0.68, 0.31), 0.06, 0.06, 12, true, true);
    b.cyl(Vec3::new(2.4, 1.0, 0.36), Vec3::new(2.6, 1.0, 0.36), 0.075, 0.075, 14, true, true);
    // pulleys and the fan belt
    steel(b, 0.25, 0.4);
    for (y, z, r) in [(0.72f32, 0.0f32, 0.115f32), (1.0, 0.0, 0.08), (1.0, 0.36, 0.05)] {
        b.cyl(Vec3::new(2.62, y, z), Vec3::new(2.68, y, z), r, r, 18, true, true);
    }
    hose(b);
    let belt: Vec<Vec3> = [(0.605f32, -0.02f32), (0.66, -0.11), (0.96, -0.08), (1.05, 0.36), (1.0, 0.41), (0.95, 0.36), (0.72, 0.115), (0.605, 0.02), (0.605, -0.02)].iter().map(|p| Vec3::new(2.65, p.0, p.1)).collect();
    b.tube(&belt, &|_| 0.012, 6, false);
    // fan and its shroud
    b.mat(L_PAINT, M_DEFAULT, rgb(0.5, 0.36, 0.06), 0.5);
    b.cyl(Vec3::new(2.68, 1.0, 0.0), Vec3::new(2.84, 1.0, 0.0), 0.06, 0.06, 12, true, true);
    for k in 0..6 {
        b.with(translate(2.8, 1.0, 0.0) * Mat4::from_rotation_x(k as f32 / 6.0 * TAU) * translate(0.0, 0.21, 0.0) * Mat4::from_rotation_y(0.42), |b| b.rbox(Vec3::ZERO, Vec3::new(0.006, 0.15, 0.055), 0.005));
    }
    dark(b);
    b.with(translate(2.76, 1.0, 0.0) * Mat4::from_rotation_z(-FRAC_PI_2), |b| b.lathe(&[(0.4, 0.0), (0.4, 0.16), (0.46, 0.2), (0.47, 0.2), (0.41, 0.15), (0.41, 0.0), (0.4, 0.0)], 28, false));
    // radiator: core block, header and bottom tanks, filler cap, the two hoses
    steel(b, 0.2, 0.4);
    b.rbox(Vec3::new(2.95, 1.385, 0.0), Vec3::new(0.05, 0.04, 0.46), 0.025);
    b.rbox(Vec3::new(2.95, 0.74, 0.0), Vec3::new(0.05, 0.04, 0.46), 0.025);
    b.cyl(Vec3::new(2.95, 1.42, 0.2), Vec3::new(2.95, 1.445, 0.2), 0.035, 0.035, 12, false, true);
    hose(b);
    b.tube(&[Vec3::new(2.9, 1.38, -0.2), Vec3::new(2.76, 1.34, -0.2), Vec3::new(2.62, 1.22, -0.1), Vec3::new(2.52, 1.16, -0.04)], &|_| 0.03, 10, false);
    b.tube(&[Vec3::new(2.9, 0.74, 0.3), Vec3::new(2.78, 0.72, 0.3), Vec3::new(2.66, 0.78, 0.26), Vec3::new(2.6, 0.86, 0.24)], &|_| 0.03, 10, false);
}

fn hood_pt(u: f32, a: f32) -> Vec3 {
    // u: 0 at the cowl, 1 at the nose; a: 0 (right sill) .. PI (left sill)
    let x = lerp(1.27, 3.1, u);
    // flat-topped, slab-sided: an alligator bonnet, tapering a little towards the radiator
    let w = lerp(0.72, 0.6, u) - 0.02 * (u * u);
    let h = lerp(0.76, 0.7, u);
    let e = 0.34;
    let (s, c) = a.sin_cos();
    Vec3::new(x, 0.74 + h * s.abs().powf(e), w * c.signum() * c.abs().powf(e))
}

fn fender_profile() -> Vec<Vec2> {
    [(3.24f32, 0.40f32), (3.22, 0.7), (3.03, 0.9), (2.7, 0.975), (1.95, 0.975), (1.55, 0.87), (1.32, 0.57), (1.05, 0.46), (-0.28, 0.46)].iter().map(|p| Vec2::new(p.0, p.1)).collect()
}

fn build_hood(b: &mut MeshBuilder, g: &mut MeshBuilder) {
    paint(b);
    b.grid(16, 26, false, |u, v| hood_pt(u, v * std::f32::consts::PI), |u, v| Vec2::new(u * 1.85, v * 2.4));
    // nose: a radiator shell whose opening follows the line of the bonnet (rounded shoulders, a flat
    // sill), open enough between the bars to see the fan and the engine behind it
    {
        use std::f32::consts::PI;
        let y0 = 0.82f32;
        // the opening: the bonnet's own outline drawn in towards the middle
        let inner = |t: f32| -> Vec3 {
            let p = hood_pt(1.0, t * PI);
            Vec3::new(3.1, y0 + (p.y - 0.74) * 0.74, p.z * 0.76)
        };
        let n = 40;
        for i in 0..n {
            let (t0, t1) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
            b.quad(hood_pt(1.0, t1 * PI), hood_pt(1.0, t0 * PI), inner(t0), inner(t1));
        }
        let (pr, pl) = (hood_pt(1.0, 0.0), hood_pt(1.0, PI));
        let (ir, il) = (inner(0.0), inner(1.0));
        b.quad(pr, pl, il, ir);
        b.quad(Vec3::new(3.1, 0.58, pr.z), Vec3::new(3.1, 0.58, pl.z), pl, pr);
        // the reveal runs back to where the radiator stands
        b.mat(L_PAINT, M_DEFAULT, rgb(0.05, 0.05, 0.05), 0.6);
        let xb = 3.0;
        for i in 0..n {
            let (p, q) = (inner(i as f32 / n as f32), inner((i + 1) as f32 / n as f32));
            b.quad(q, p, Vec3::new(xb, p.y, p.z), Vec3::new(xb, q.y, q.z));
        }
        b.quad(ir, il, Vec3::new(xb, il.y, il.z), Vec3::new(xb, ir.y, ir.z));
        // a bright bead round the opening
        chrome(b);
        let mut bead: Vec<Vec3> = (0..=n).map(|i| inner(i as f32 / n as f32) + Vec3::new(0.006, 0.0, 0.0)).collect();
        bead.push(bead[0]);
        b.tube(&bead, &|_| 0.014, 8, false);
        b.mat(L_PAINT, M_DEFAULT, rgb(0.05, 0.05, 0.05), 0.6);
        // height of the opening at a given z
        let top_at = |z: f32| -> f32 {
            let mut best = (1e9f32, y0);
            for k in 0..=200 {
                let p = inner(k as f32 / 200.0);
                if (p.z - z).abs() < best.0 {
                    best = ((p.z - z).abs(), p.y);
                }
            }
            best.1
        };
        // radiator: the core's face of fins and tubes, set back in the shell
        b.mat(L_RADIATOR, M_METAL, rgb(0.5, 0.5, 0.5), 0.5);
        b.uv_scale = 5.0;
        {
            let m = 20;
            for i in 0..m {
                let (z0, z1) = (lerp(-0.4, 0.4, i as f32 / m as f32), lerp(-0.4, 0.4, (i + 1) as f32 / m as f32));
                let (t0, t1) = (top_at(z0) + 0.02, top_at(z1) + 0.02);
                let (a0, a1, a2, a3) = (b.v(Vec3::new(2.99, y0 - 0.03, z0), Vec3::X, Vec2::new(z0, y0)), b.v(Vec3::new(2.99, y0 - 0.03, z1), Vec3::X, Vec2::new(z1, y0)), b.v(Vec3::new(2.99, t1, z1), Vec3::X, Vec2::new(z1, t1)), b.v(Vec3::new(2.99, t0, z0), Vec3::X, Vec2::new(z0, t0)));
                b.quad_idx(a0, a1, a2, a3);
            }
        }
        b.uv_scale = 1.0;
        // the shell: a rolled rim round the opening, a sill bar, and the guard of slender upright bars
        // with three cross straps riveted over them
        light_paint(b);
        let rim: Vec<Vec3> = (0..=n).map(|i| inner(i as f32 / n as f32) + Vec3::new(0.012, 0.0, 0.0)).collect();
        b.tube(&rim, &|_| 0.028, 16, false);
        b.cyl(ir + Vec3::new(0.012, 0.0, 0.0), il + Vec3::new(0.012, 0.0, 0.0), 0.028, 0.028, 16, true, true);
        let nb = 13;
        for k in 0..nb {
            let z = -0.37 + k as f32 * 0.74 / (nb - 1) as f32;
            let h = top_at(z) - y0;
            // each bar a round-fronted strip, none quite straight any more
            let bow = 0.004 * ((k * 7 % 5) as f32 - 2.0);
            let path: Vec<Vec3> = (0..=6).map(|j| {
                let f = j as f32 / 6.0;
                Vec3::new(3.108 + bow * (f * std::f32::consts::PI).sin(), y0 - 0.01 + (h + 0.02) * f, z + bow * 0.6 * (f * std::f32::consts::PI).sin())
            }).collect();
            b.tube(&path, &|_| 0.0095, 8, false);
        }
        for f in [0.2f32, 0.5, 0.8] {
            let y = y0 + (top_at(0.0) - y0) * f;
            // (a strap is as wide as the opening is at its height)
            let mut zw = 0.36f32;
            for k in 0..=40 {
                let z = k as f32 * 0.01;
                if top_at(z) > y + 0.01 {
                    zw = z;
                }
            }
            b.rbox(Vec3::new(3.12, y, 0.0), Vec3::new(0.004, 0.014, zw.min(ir.z - 0.012)), 0.003);
            steel(b, 0.4, 0.4);
            for k in 0..nb {
                let z = -0.37 + k as f32 * 0.74 / (nb - 1) as f32;
                if z.abs() < zw {
                    b.cyl(Vec3::new(3.124, y, z), Vec3::new(3.129, y, z), 0.006, 0.005, 6, false, true);
                }
            }
            light_paint(b);
        }
        // the hole for the starting handle, with its flap
        b.mat(L_WHITE, M_DEFAULT, rgb(0.01, 0.01, 0.01), 0.9);
        b.cyl(Vec3::new(3.1, 0.7, 0.0), Vec3::new(3.136, 0.7, 0.0), 0.03, 0.03, 12, false, true);
        steel(b, 0.25, 0.45);
        b.cyl(Vec3::new(3.12, 0.7, 0.0), Vec3::new(3.14, 0.7, 0.0), 0.04, 0.036, 12, false, false);
    }
    // badge
    chrome(b);
    b.rbox(Vec3::new(3.125, 1.405, 0.0), Vec3::new(0.008, 0.016, 0.12), 0.005);
    // hood centre hinge, side louvres and latches
    steel(b, 0.35, 0.35);
    let hinge: Vec<Vec3> = (0..=10).map(|i| hood_pt(i as f32 / 10.0, std::f32::consts::FRAC_PI_2) + Vec3::Y * 0.006).collect();
    b.tube(&hinge, &|_| 0.012, 5, false);
    for s in [0.0f32, 1.0] {
        let a = if s == 0.0 { 0.2 } else { std::f32::consts::PI - 0.2 };
        b.mat(L_WHITE, M_DEFAULT, rgb(0.012, 0.012, 0.012), 0.8);
        for k in 0..9 {
            let u = 0.22 + k as f32 * 0.06;
            let p = hood_pt(u, a);
            let nrm = Vec3::new(0.0, 0.0, p.z.signum());
            b.with(Mat4::from_translation(p + nrm * 0.004) * Mat4::from_rotation_z(-0.25), |b| b.rbox(Vec3::ZERO, Vec3::new(0.012, 0.13, 0.006), 0.004));
        }
        steel(b, 0.5, 0.3);
        for u in [0.12f32, 0.88] {
            let p = hood_pt(u, if s == 0.0 { 0.05 } else { std::f32::consts::PI - 0.05 });
            b.rbox(p + Vec3::new(0.0, 0.03, p.z.signum() * 0.012), Vec3::new(0.03, 0.045, 0.01), 0.006);
        }
    }
    build_engine(b);
    // air cleaner (the mushroom beside the bonnet)
    b.mat(L_PAINT, M_PAINT, rgb(0.05, 0.055, 0.05), 0.45);
    b.cyl(Vec3::new(1.52, 1.0, 0.86), Vec3::new(1.52, 1.5, 0.86), 0.07, 0.07, 10, false, false);
    b.with(translate(1.52, 1.5, 0.86), |b| b.lathe(&[(0.07, 0.0), (0.16, 0.03), (0.17, 0.12), (0.12, 0.2), (0.0, 0.22)], 14, false));
    // ---------------- front fenders with running boards
    let prof = fender_profile();
    let segs = (prof.len() - 1) as f32;
    for s in [-1.0f32, 1.0] {
        let surf = |u: f32, v: f32, lower: f32| -> Vec3 {
            let p = catmull(&prof, u * segs, false);
            // a crowned top that rolls over into a short outer skirt
            let across = (v / 0.84).min(1.0);
            let crown = 0.035 * (1.0 - (across * 2.0 - 1.0).powi(2));
            let roll = smoothstep(0.62, 0.86, v);
            let skirt = smoothstep(0.84, 1.0, v);
            Vec3::new(p.x, p.y + crown - roll * roll * 0.05 - skirt * 0.11 - lower, s * (lerp(0.6, 1.27, across) + 0.02 * (roll - skirt * 0.6)))
        };
        paint(b);
        b.grid(40, 12, s < 0.0, |u, v| surf(u, v, 0.0), |u, v| Vec2::new(u * 5.0, v * 0.7));
        dark(b);
        b.grid(40, 12, s > 0.0, |u, v| surf(u, v, 0.03), |u, v| Vec2::new(u * 5.0, v * 0.7));
        // inner skirt between fender and bonnet
        b.grid(
            20,
            1,
            s > 0.0,
            |u, v| {
                let p = catmull(&prof, u * 5.6, false);
                Vec3::new(p.x, lerp(p.y, 0.5, v), s * 0.6)
            },
            |u, v| Vec2::new(u * 3.0, v),
        );
        // headlamp pod on a bracket, lens and bezel
        b.with(translate(3.02, 0.98, s * 0.80) * Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2), |b| {
            paint(b);
            b.lathe(&[(0.0, -0.2), (0.07, -0.17), (0.12, -0.08), (0.135, 0.06), (0.135, 0.15)], 20, false);
            chrome(b);
            b.lathe(&[(0.135, 0.15), (0.142, 0.17), (0.132, 0.19), (0.118, 0.182)], 20, false);
        });
        lamp(b, g, Vec3::new(3.02 + 0.176, 0.98, s * 0.80), 1.0, 0.119, 0.12, 0.03, M_LAMP_HEAD, rgb(0.92, 0.92, 0.9), rgb(1.0, 1.0, 1.0));
        dark(b);
        b.rbox(Vec3::new(3.0, 0.84, s * 0.8), Vec3::new(0.03, 0.07, 0.03), 0.01);
        // indicators on the fender
        b.mat(L_WHITE, M_DEFAULT, rgb(0.9, 0.42, 0.04), 0.2);
        b.rbox(Vec3::new(2.86, 1.0, s * 1.14), Vec3::new(0.05, 0.022, 0.035), 0.014);
        // step tread on the running board
        b.mat(L_TREAD, M_DEFAULT, rgb(0.62, 0.62, 0.6), 0.0);
        b.uv_scale = 1.6;
        b.rbox(Vec3::new(0.39, 0.468, s * 1.07), Vec3::new(0.44, 0.008, 0.18), 0.006);
        // the cab is a long way up: a stirrup step hangs under the board on two flat hangers, its tread a
        // strip of the same chequer plate bent up at the back
        b.rbox(Vec3::new(0.62, -0.045, s * 1.235), Vec3::new(0.2, 0.007, 0.075), 0.005);
        b.uv_scale = 1.0;
        dark(b);
        for dx in [-0.19f32, 0.19] {
            b.boxx(Vec3::new(0.62 + dx, 0.2, s * 1.29), Vec3::new(0.022, 0.255, 0.005));
            b.boxx(Vec3::new(0.62 + dx, -0.052, s * 1.235), Vec3::new(0.022, 0.006, 0.07));
        }
        b.boxx(Vec3::new(0.62, -0.052, s * 1.165), Vec3::new(0.2, 0.02, 0.005));
        steel(b, 0.35, 0.4);
        b.detail = 1;
        for dx in [-0.19f32, 0.19] {
            for y in [0.4f32, 0.3] {
                b.cyl(Vec3::new(0.62 + dx, y, s * 1.294), Vec3::new(0.62 + dx, y, s * 1.303), 0.009, 0.008, 6, false, true);
            }
        }
        b.detail = 2;
    }
}

fn build_cab(b: &mut MeshBuilder, g: &mut MeshBuilder) {
    let keys = [
        Lvl { y: 0.60, xf: 1.27, xb: -0.30, w: 1.035, r: 0.07 },
        Lvl { y: 0.70, xf: 1.28, xb: -0.30, w: 1.055, r: 0.10 },
        Lvl { y: 1.50, xf: 1.28, xb: -0.30, w: 1.06, r: 0.11 },
        Lvl { y: 1.56, xf: 1.27, xb: -0.295, w: 1.05, r: 0.11 },
        Lvl { y: 2.16, xf: 1.15, xb: -0.27, w: 0.99, r: 0.12 },
        Lvl { y: 2.22, xf: 1.135, xb: -0.26, w: 0.975, r: 0.14 },
        Lvl { y: 2.30, xf: 1.06, xb: -0.20, w: 0.92, r: 0.20 },
        Lvl { y: 2.345, xf: 0.9, xb: -0.06, w: 0.78, r: 0.28 },
        Lvl { y: 2.362, xf: 0.68, xb: 0.16, w: 0.5, r: 0.3 },
    ];
    let mut ys: Vec<f32> = Vec::new();
    let push = |a: f32, bb: f32, n: usize, ys: &mut Vec<f32>| {
        for i in 0..n {
            ys.push(lerp(a, bb, i as f32 / n as f32));
        }
    };
    push(0.60, 0.70, 1, &mut ys);
    push(0.70, 1.50, 4, &mut ys);
    push(1.50, 1.56, 1, &mut ys);
    push(1.56, 2.16, 3, &mut ys);
    push(2.16, 2.22, 1, &mut ys);
    push(2.22, 2.30, 2, &mut ys);
    push(2.30, 2.345, 2, &mut ys);
    push(2.345, 2.362, 1, &mut ys);
    ys.push(2.362);
    let counts = [4usize, 3, 16, 3, 10, 3, 16, 3, 4];
    let mut cols: Vec<(u8, f32)> = Vec::new();
    for (seg, n) in counts.iter().enumerate() {
        for i in 0..*n {
            cols.push((seg as u8, i as f32 / *n as f32));
        }
    }
    let nc = cols.len();
    let nl = ys.len();
    let pt = |li: usize, ci: usize| -> Vec3 {
        let l = lvl_at(&keys, ys[li]);
        let (seg, t) = cols[ci % nc];
        cab_point(&l, seg, t)
    };
    let mut pos = vec![Vec3::ZERO; nc * nl];
    let mut nrm = vec![Vec3::Y; nc * nl];
    for li in 0..nl {
        for ci in 0..nc {
            pos[li * nc + ci] = pt(li, ci);
            let du = pt(li, ci + 1) - pt(li, ci + nc - 1);
            let dv = pt((li + 1).min(nl - 1), ci) - pt(li.saturating_sub(1), ci);
            let n = du.cross(dv).normalize_or_zero();
            nrm[li * nc + ci] = if n.length_squared() > 0.5 { n } else { Vec3::Y };
        }
    }
    let seg_start = |seg: u8| -> usize { cols.iter().position(|c| c.0 == seg).unwrap() };
    let lvl_of = |y: f32| -> usize {
        let mut best = 0;
        let mut bd = 1e9;
        for (i, yy) in ys.iter().enumerate() {
            if (yy - y).abs() < bd {
                bd = (yy - y).abs();
                best = i;
            }
        }
        best
    };
    // pane id per quad (0 = body)
    let pane = |li: usize, ci: usize| -> u8 {
        let (seg, t) = cols[ci];
        let ym = (ys[li] + ys[li + 1]) * 0.5;
        let win = ym > 1.56 && ym < 2.16;
        match seg {
            4 if win => {
                if t < 0.5 {
                    2
                } else {
                    1
                }
            }
            2 if win && t > 0.24 && t < 0.93 => 4,
            6 if win && t > 0.06 && t < 0.75 => 3,
            0 if ym > 1.76 && ym < 2.16 && t < 0.74 => 5,
            8 if ym > 1.76 && ym < 2.16 && t >= 0.24 => 5,
            _ => 0,
        }
    };
    for li in 0..nl - 1 {
        for ci in 0..nc {
            let c1 = (ci + 1) % nc;
            let idx = [li * nc + ci, li * nc + c1, (li + 1) * nc + c1, (li + 1) * nc + ci];
            let p = pane(li, ci);
            if p == 0 {
                paint(b);
                let mut vi = [0u32; 4];
                for k in 0..4 {
                    vi[k] = b.v(pos[idx[k]], nrm[idx[k]], Vec2::new(ci as f32 * 0.07 + if k == 1 || k == 2 { 0.07 } else { 0.0 }, pos[idx[k]].y));
                }
                b.quad_idx(vi[0], vi[1], vi[2], vi[3]);
                // inner skin
                interior(b);
                for k in 0..4 {
                    vi[k] = b.v(pos[idx[k]] - nrm[idx[k]] * 0.035, -nrm[idx[k]], Vec2::new(ci as f32 * 0.07, pos[idx[k]].y));
                }
                b.quad_idx(vi[0], vi[3], vi[2], vi[1]);
            } else {
                g.mat(L_WHITE, M_GLASS, [255, 255, 255, 255], p as f32 / 255.0);
                let mut vi = [0u32; 4];
                for k in 0..4 {
                    vi[k] = g.v(pos[idx[k]] - nrm[idx[k]] * 0.014, nrm[idx[k]], Vec2::ZERO);
                }
                g.quad_idx(vi[0], vi[1], vi[2], vi[3]);
            }
        }
    }
    // roof cap, outside and headliner
    {
        let li = nl - 1;
        let c = Vec3::new(0.42, 2.366, 0.0);
        for inner in [false, true] {
            if inner {
                interior(b)
            } else {
                paint(b)
            }
            let n = if inner { -Vec3::Y } else { Vec3::Y };
            let off = if inner { Vec3::Y * -0.035 } else { Vec3::ZERO };
            let cv = b.v(c + off, n, Vec2::ZERO);
            let base = b.mesh.verts.len() as u32;
            for ci in 0..nc {
                b.v(pos[li * nc + ci] + off, n, Vec2::new(pos[li * nc + ci].x, pos[li * nc + ci].z));
            }
            for ci in 0..nc as u32 {
                if inner {
                    b.tri(cv, base + (ci + 1) % nc as u32, base + ci);
                } else {
                    b.tri(cv, base + ci, base + (ci + 1) % nc as u32);
                }
            }
        }
    }
    let surf = |li: usize, ci: usize, off: f32| -> Vec3 { pos[li * nc + ci % nc] + nrm[li * nc + ci % nc] * off };
    // A window is not a rectangle cut in a sheet. Its corners are radiused, the front edge of a door glass
    // leans back with the screen pillar, and the rubber follows that line. The glass behind is a plain
    // rectangle; body metal (outside) and trim (inside) cover what lies beyond the true opening.
    // `rake` pulls the two top corners in (at c0 and at c1), `rad` are the corner radii: bottom c0, bottom c1,
    // top c1, top c0.
    let shaped = |b: &mut MeshBuilder, c0: usize, c1: usize, y0: f32, y1: f32, rake: [f32; 2], rad: [f32; 4], gr: f32| {
        let (l0, l1) = (lvl_of(y0), lvl_of(y1));
        let (p00, p10, p11, p01) = (surf(l0, c0, 0.0), surf(l0, c1, 0.0), surf(l1, c1, 0.0), surf(l1, c0, 0.0));
        let n = (nrm[l0 * nc + c0 % nc] + nrm[l0 * nc + c1 % nc] + nrm[l1 * nc + c1 % nc] + nrm[l1 * nc + c0 % nc]).normalize();
        let (w, h) = (((p10 - p00).length() + (p11 - p01).length()) * 0.5, ((p01 - p00).length() + (p11 - p10).length()) * 0.5);
        let at = |q: Vec2, off: f32| -> Vec3 {
            let (u, v) = (q.x / w, q.y / h);
            p00.lerp(p10, u).lerp(p01.lerp(p11, u), v) + n * off
        };
        let quad = [Vec2::new(0.0, 0.0), Vec2::new(w, 0.0), Vec2::new(w - rake[1], h), Vec2::new(rake[0], h)];
        let mut outline: Vec<Vec2> = Vec::new();
        for k in 0..4 {
            let (pv, cu, nx) = (quad[(k + 3) % 4], quad[k], quad[(k + 1) % 4]);
            let (d0, d1) = ((pv - cu).normalize(), (nx - cu).normalize());
            let half = d0.dot(d1).clamp(-1.0, 1.0).acos() * 0.5;
            let t = rad[k] / half.tan();
            let centre = cu + (d0 + d1).normalize() * (rad[k] / half.sin());
            let (v0, v1) = (cu + d0 * t - centre, cu + d1 * t - centre);
            for j in 0..=7 {
                outline.push(centre + v0.lerp(v1, j as f32 / 7.0).normalize() * rad[k]);
            }
        }
        // a point of the outline in the direction of each corner of the glass, so the cover reaches into it
        let c = Vec2::new(w * 0.5, h * 0.5);
        for corner in [Vec2::new(0.0, 0.0), Vec2::new(w, 0.0), Vec2::new(w, h), Vec2::new(0.0, h)] {
            let d = corner - c;
            for i in 0..outline.len() {
                let (a, e) = (outline[i], outline[(i + 1) % outline.len()]);
                let se = e - a;
                let det = d.x * (-se.y) - d.y * (-se.x);
                if det.abs() < 1e-8 {
                    continue;
                }
                let r = a - c;
                let s1 = (r.x * (-se.y) - r.y * (-se.x)) / det;
                let t1 = (d.x * r.y - d.y * r.x) / det;
                if s1 > 0.0 && t1 > 1e-4 && t1 < 1.0 - 1e-4 {
                    outline.insert(i + 1, a + se * t1);
                    break;
                }
            }
        }
        let proj = |o: Vec2| -> Vec2 {
            let d = o - c;
            let k = (w * 0.5 / d.x.abs().max(1e-6)).min(h * 0.5 / d.y.abs().max(1e-6));
            c + d * k
        };
        let m = outline.len();
        for inner in [false, true] {
            if inner {
                interior(b)
            } else {
                paint(b)
            }
            let (off, nn) = if inner { (-0.033, -n) } else { (0.003, n) };
            for i in 0..m {
                let (o0, o1) = (outline[i], outline[(i + 1) % m]);
                let (r0, r1) = (proj(o0), proj(o1));
                if (o0 - r0).length() + (o1 - r1).length() < 2e-4 {
                    continue;
                }
                let pts = [at(o0, off), at(o1, off), at(r1, off), at(r0, off)];
                let vi = pts.map(|q| b.v(q, nn, Vec2::new(q.x + q.z, q.y)));
                let gn = (pts[2] - pts[0]).cross(pts[3] - pts[1]);
                if gn.dot(nn) > 0.0 {
                    b.quad_idx(vi[0], vi[1], vi[2], vi[3]);
                } else {
                    b.quad_idx(vi[0], vi[3], vi[2], vi[1]);
                }
            }
        }
        rubber(b);
        let mut path: Vec<Vec3> = outline.iter().map(|q| at(*q, 0.004)).collect();
        path.push(path[0]);
        path.push(path[1]);
        b.tube(&path, &|_| gr, 6, false);
    };
    let ws = seg_start(4);
    shaped(b, ws, ws + counts[4], 1.56, 2.16, [0.035, 0.035], [0.05, 0.05, 0.1, 0.1], 0.02);
    let rs = seg_start(2);
    shaped(b, rs + 4, rs + 15, 1.56, 2.16, [0.0, 0.13], [0.05, 0.045, 0.06, 0.11], 0.018);
    let ls = seg_start(6);
    shaped(b, ls + 1, ls + 12, 1.56, 2.16, [0.13, 0.0], [0.045, 0.05, 0.11, 0.06], 0.018);
    shaped(b, seg_start(8) + 1, nc + 3, 1.76, 2.16, [0.02, 0.02], [0.06, 0.06, 0.08, 0.08], 0.016);
    // the lines pressed and welded into a cab: a drip rail over each door, a swage along the flank at the
    // height of the door handle, a rib round the roof
    paint(b);
    for st in [rs, ls] {
        let lr = lvl_of(2.22);
        let rail: Vec<Vec3> = (st - 2..=st + 18).map(|c| surf(lr, c, 0.004)).collect();
        b.tube(&rail, &|i| if i == 0 || i == 20 { 0.004 } else { 0.012 }, 6, true);
        let lb = lvl_of(1.1);
        let bead: Vec<Vec3> = (st..=st + 16).map(|c| surf(lb, c, -0.004)).collect();
        b.tube(&bead, &|_| 0.011, 6, true);
        let lw = lvl_of(1.5);
        let waist: Vec<Vec3> = (st..=st + 16).map(|c| surf(lw, c, -0.005)).collect();
        b.tube(&waist, &|_| 0.009, 6, true);
    }
    // windscreen centre pillar and door quarter bars
    paint(b);
    {
        let (l0, l1) = (lvl_of(1.56), lvl_of(2.16));
        let p: Vec<Vec3> = (l0..=l1).map(|l| surf(l, ws + counts[4] / 2, 0.0)).collect();
        b.tube(&p, &|_| 0.028, 6, false);
        for (st, k) in [(rs, 12usize), (ls, 4)] {
            let p: Vec<Vec3> = (l0..=l1).map(|l| surf(l, st + k, 0.0)).collect();
            b.tube(&p, &|_| 0.014, 5, false);
        }
    }
    // door seams, handles, hinges
    for (st, c_rear, c_front, sgn) in [(rs, 3usize, 15usize, 1.0f32), (ls, 13, 1, -1.0)] {
        b.mat(L_WHITE, M_DEFAULT, rgb(0.01, 0.012, 0.012), 0.8);
        let (l0, l1) = (lvl_of(0.70), lvl_of(2.22));
        let (ca, cb) = (st + c_rear.min(c_front), st + c_rear.max(c_front));
        for c in [ca, cb] {
            let p: Vec<Vec3> = (l0..=l1).map(|l| surf(l, c, -0.002)).collect();
            b.tube(&p, &|_| 0.007, 4, false);
        }
        for l in [l0, l1] {
            let p: Vec<Vec3> = (ca..=cb).map(|c| surf(l, c, -0.002)).collect();
            b.tube(&p, &|_| 0.007, 4, false);
        }
        chrome(b);
        let hc = st + if sgn > 0.0 { c_rear + 1 } else { c_rear - 1 };
        b.rbox(surf(lvl_of(1.3), hc, 0.022), Vec3::new(0.08, 0.016, 0.016), 0.008);
        dark(b);
        for y in [0.9f32, 1.4] {
            b.rbox(surf(lvl_of(y), st + c_front, 0.01), Vec3::new(0.035, 0.035, 0.014), 0.006);
        }
    }
    // sun visor over the windscreen, roof marker lamps, mirrors, wipers
    paint(b);
    b.with(translate(1.2, 2.2, 0.0) * Mat4::from_rotation_z(-0.5), |b| b.rbox(Vec3::new(0.09, 0.0, 0.0), Vec3::new(0.13, 0.012, 0.98), 0.01));
    chrome(b);
    b.with(translate(1.2, 2.2, 0.0) * Mat4::from_rotation_z(-0.5), |b| b.cyl(Vec3::new(0.225, 0.0, -0.98), Vec3::new(0.225, 0.0, 0.98), 0.014, 0.014, 8, true, true));
    b.mat(L_WHITE, M_DEFAULT, rgb(0.9, 0.42, 0.04), 0.2);
    for z in [-0.5f32, 0.0, 0.5] {
        b.rbox(Vec3::new(0.95, 2.36, z), Vec3::new(0.035, 0.018, 0.035), 0.012);
    }
    for s in [-1.0f32, 1.0] {
        chrome(b);
        let m0 = Vec3::new(1.15, 1.7, s * 1.05);
        let m1 = Vec3::new(1.3, 1.9, s * 1.42);
        let m2 = Vec3::new(1.12, 2.1, s * 1.03);
        b.tube(&[m0, m1, m2], &|_| 0.017, 10, false);
        // a brace back to the door pillar, and the feet the arms are bolted through
        b.tube(&[m1 + Vec3::new(-0.01, 0.06, -s * 0.02), Vec3::new(0.9, 1.92, s * 1.045)], &|_| 0.011, 8, false);
        dark(b);
        for (f, h) in [(m0, 0.045f32), (m2, 0.045), (Vec3::new(0.9, 1.92, s * 1.045), 0.03)] {
            b.boxx(Vec3::new(f.x, f.y, s * (f.z.abs() - 0.012)), Vec3::new(h, 0.03, 0.012));
        }
        steel(b, 0.4, 0.4);
        b.detail = 1;
        for f in [m0, m2] {
            for dx in [-0.028f32, 0.028] {
                b.cyl(Vec3::new(f.x + dx, f.y, s * (f.z.abs() - 0.002)), Vec3::new(f.x + dx, f.y, s * (f.z.abs() + 0.008)), 0.008, 0.007, 6, false, true);
            }
        }
        b.detail = 2;
        chrome(b);
        // air horns on the roof: a long trumpet and a short one
        for (k, len) in [(0.0f32, 0.46f32), (1.0, 0.36)] {
            let z = s * (0.22 + 0.11 * k);
            let x0 = 0.66;
            b.cyl(Vec3::new(x0, 2.43, z), Vec3::new(x0 + len * 0.7, 2.43, z), 0.017, 0.026, 10, true, false);
            b.cyl(Vec3::new(x0 + len * 0.7, 2.43, z), Vec3::new(x0 + len, 2.43, z), 0.026, 0.06, 12, false, false);
            b.cyl(Vec3::new(x0 + 0.06, 2.37, z), Vec3::new(x0 + 0.06, 2.43, z), 0.012, 0.012, 6, false, false);
        }
        // (black pressed-steel backs: only the glass is bright)
        dark(b);
        b.rbox(m1 + Vec3::new(0.0, -0.02, s * 0.03), Vec3::new(0.022, 0.17, 0.09), 0.021);
        b.tube(&[m0, m1 + Vec3::new(0.0, -0.1, 0.0)], &|_| 0.012, 6, false);
        // the clamp that holds the head to the arm
        b.rbox(m1 + Vec3::new(0.012, 0.0, 0.0), Vec3::new(0.024, 0.03, 0.03), 0.008);
        b.mat(L_WHITE, M_METAL, rgb(0.97, 0.98, 0.99), 0.02);
        b.boxx(m1 + Vec3::new(-0.0235, -0.02, s * 0.03), Vec3::new(0.002, 0.155, 0.078));
        // wipers, parked low across the glass: a spindle through the scuttle, a sprung arm, the blade in its
        // steel bridge with a rubber edge
        let gx = |y: f32| 1.27 - (y - 1.56) * 0.2;
        let piv = Vec3::new(gx(1.545) + 0.012, 1.545, s * 0.16);
        let tip = Vec3::new(gx(1.67) + 0.03, 1.67, s * 0.56);
        steel(b, 0.25, 0.4);
        b.cyl(piv - Vec3::X * 0.02, piv + Vec3::X * 0.022, 0.014, 0.012, 8, false, true);
        b.tube(&[piv + Vec3::X * 0.02, piv.lerp(tip, 0.3) + Vec3::X * 0.022, tip], &|i| if i == 0 { 0.008 } else { 0.0055 }, 6, true);
        let (ba, bb) = (Vec3::new(gx(1.625) + 0.02, 1.625, s * 0.3), Vec3::new(gx(1.715) + 0.02, 1.715, s * 0.82));
        b.tube(&[ba, ba.lerp(bb, 0.25) + Vec3::X * 0.012, tip + Vec3::X * 0.002, ba.lerp(bb, 0.75) + Vec3::X * 0.012, bb], &|_| 0.0045, 5, true);
        b.mat(L_RUBBER, M_RUBBER, rgb(0.03, 0.03, 0.03), 0.0);
        b.tube(&[ba - Vec3::X * 0.004, bb - Vec3::X * 0.004], &|_| 0.0075, 5, true);
    }
    // cab floor (rubber mat) and underside
    b.mat(L_RUBBER, M_RUBBER, rgb(0.06, 0.06, 0.06), 0.0);
    b.uv_scale = 2.0;
    b.quad(Vec3::new(-0.27, 0.64, 1.0), Vec3::new(1.25, 0.64, 1.0), Vec3::new(1.25, 0.64, -1.0), Vec3::new(-0.27, 0.64, -1.0));
    dark(b);
    b.quad(Vec3::new(-0.27, 0.6, -1.0), Vec3::new(1.25, 0.6, -1.0), Vec3::new(1.25, 0.6, 1.0), Vec3::new(-0.27, 0.6, 1.0));
}

fn build_interior(b: &mut MeshBuilder) {
    // dashboard
    interior(b);
    b.rbox(Vec3::new(1.12, 1.44, 0.0), Vec3::new(0.11, 0.1, 0.99), 0.03);
    b.mat(L_RUBBER, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.6);
    b.rbox(Vec3::new(1.1, 1.545, 0.0), Vec3::new(0.13, 0.015, 0.99), 0.012);
    // instrument panel in front of the driver
    b.mat(L_WHITE, M_DEFAULT, rgb(0.015, 0.015, 0.015), 0.5);
    b.rbox(Vec3::new(1.016, 1.455, -0.52), Vec3::new(0.008, 0.085, 0.3), 0.006);
    let gauge = |b: &mut MeshBuilder, c: Vec3, r: f32, ticks: usize| {
        use std::f32::consts::TAU;
        // dial sunk into the panel behind a rolled chrome bezel
        b.mat(L_WHITE, M_DEFAULT, rgb(0.012, 0.012, 0.012), 0.5);
        b.cyl(c - Vec3::X * 0.012, c + Vec3::X * 0.004, r + 0.002, r + 0.002, 36, false, false);
        steel(b, 0.78, 0.14);
        let bez: Vec<Vec3> = (0..=36).map(|i| {
            let a = i as f32 / 36.0 * TAU;
            c - Vec3::X * 0.012 + Vec3::new(0.0, a.cos(), a.sin()) * (r + 0.004)
        }).collect();
        b.tube(&bez, &|_| 0.0042, 8, false);
        b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.022, 0.02), 0.35);
        b.cyl(c + Vec3::X * 0.004, c + Vec3::X * 0.003, r + 0.002, r + 0.002, 36, false, true);
        b.mat(L_WHITE, M_EMISSIVE, rgb(0.11, 0.12, 0.1), 0.5);
        for k in 0..ticks {
            let a = lerp(-2.2, 2.2, k as f32 / (ticks - 1) as f32);
            let d = Vec3::new(0.0, a.cos(), a.sin());
            let len = if k % 2 == 0 { 0.012 } else { 0.007 };
            b.with(Mat4::from_translation(c + Vec3::X * 0.002 + d * (r - len - 0.004)) * Mat4::from_rotation_x(a), |b| b.boxx(Vec3::ZERO, Vec3::new(0.0006, len, 0.0018)));
        }
        // small ticks between the long ones
        for k in 0..(ticks - 1) * 4 {
            if k % 4 == 0 {
                continue;
            }
            let a = lerp(-2.2, 2.2, k as f32 / ((ticks - 1) * 4) as f32);
            let d = Vec3::new(0.0, a.cos(), a.sin());
            b.with(Mat4::from_translation(c + Vec3::X * 0.002 + d * (r - 0.0065)) * Mat4::from_rotation_x(a), |b| b.boxx(Vec3::ZERO, Vec3::new(0.0005, 0.0028, 0.0008)));
        }
    };
    gauge(b, GAUGE_SPEED - Vec3::X * 0.002, 0.075, 13);
    gauge(b, GAUGE_RPM - Vec3::X * 0.002, 0.075, 11);
    for z in [-0.25f32, -0.79] {
        gauge(b, Vec3::new(1.01, 1.50, z), 0.035, 5);
        gauge(b, Vec3::new(1.01, 1.415, z), 0.035, 5);
    }
    // a padded cowl shades the instruments
    b.mat(L_LEATHER, M_DEFAULT, rgb(0.07, 0.065, 0.06), 0.0);
    b.uv_scale = 2.5;
    let cowl = |u: f32, v: f32| -> Vec3 {
        let a = lerp(-0.12, std::f32::consts::PI + 0.12, u);
        // the lip nearest the driver droops and rolls under
        let reach = lerp(1.03, 0.9, v) + 0.012 * (v * std::f32::consts::PI).sin();
        let lift = 1.0 + 0.05 * (1.0 - v);
        Vec3::new(reach, 1.445 + a.sin() * 0.125 * lift, -0.52 - a.cos() * 0.37)
    };
    b.grid(28, 6, false, cowl, |u, v| Vec2::new(u * 1.2, v * 0.3));
    let lip: Vec<Vec3> = (0..=28).map(|i| cowl(i as f32 / 28.0, 1.0)).collect();
    b.tube(&lip, &|_| 0.011, 8, true);
    // switches and warning lamps
    for k in 0..6 {
        let z = 0.0 + k as f32 * 0.09;
        // toggle switch: chrome collar, bat-handle lever thrown up or down
        steel(b, 0.7, 0.2);
        b.cyl(Vec3::new(1.012, 1.4, z), Vec3::new(1.0, 1.4, z), 0.0095, 0.0095, 12, false, true);
        let up = if k % 2 == 0 { 0.012 } else { -0.012 };
        b.cyl(Vec3::new(1.0, 1.4, z), Vec3::new(0.972, 1.4 + up, z), 0.0035, 0.0052, 10, false, false);
        b.ellipsoid(Vec3::new(0.972, 1.4 + up, z), Vec3::splat(0.0056), 10, 6, |_| 0.0);
        // jewel lamp in a chrome ring
        b.cyl(Vec3::new(1.012, 1.47, z), Vec3::new(1.0, 1.47, z), 0.0135, 0.0125, 16, false, true);
        let c = [rgb(0.5, 0.02, 0.02), rgb(0.02, 0.35, 0.05), rgb(0.5, 0.3, 0.02)][k % 3];
        b.mat(L_WHITE, M_DEFAULT, c, 0.12);
        b.ellipsoid(Vec3::new(1.001, 1.47, z), Vec3::new(0.007, 0.0095, 0.0095), 14, 8, |_| 0.0);
    }
    // glove box lid and grab handle on the passenger side
    interior(b);
    b.rbox(Vec3::new(1.008, 1.44, 0.6), Vec3::new(0.006, 0.06, 0.2), 0.004);
    steel(b, 0.5, 0.3);
    b.tube(&[Vec3::new(1.0, 1.52, 0.42), Vec3::new(0.94, 1.53, 0.45), Vec3::new(0.94, 1.53, 0.75), Vec3::new(1.0, 1.52, 0.78)], &|_| 0.011, 6, false);
    // steering column
    dark(b);
    b.cyl(STEER_HUB + Vec3::new(0.04, -0.06, 0.0), Vec3::new(1.2, 0.95, -0.52), 0.028, 0.028, 18, false, false);
    // indicator stalk
    steel(b, 0.6, 0.25);
    b.cyl(STEER_HUB + Vec3::new(0.09, -0.12, 0.0), STEER_HUB + Vec3::new(0.06, -0.07, -0.17), 0.006, 0.005, 8, false, false);
    b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.3);
    b.ellipsoid(STEER_HUB + Vec3::new(0.06, -0.07, -0.17), Vec3::new(0.011, 0.011, 0.02), 12, 8, |_| 0.0);
    // seats: driver's seat and a passenger bench
    let seat = |b: &mut MeshBuilder, z: f32, hw: f32| {
        b.mat(L_LEATHER, M_DEFAULT, rgb(0.5, 0.42, 0.36), 0.0);
        b.uv_scale = 1.4;
        b.uv_scale = 1.5;
        b.rbox(Vec3::new(0.28, 1.06, z), Vec3::new(0.26, 0.075, hw), 0.05);
        b.with(translate(-0.04, 1.47, z) * Mat4::from_rotation_z(0.14), |b| b.rbox(Vec3::ZERO, Vec3::new(0.065, 0.36, hw), 0.05));
        dark(b);
        b.rbox(Vec3::new(0.28, 0.82, z), Vec3::new(0.22, 0.17, hw - 0.04), 0.02);
    };
    seat(b, -0.52, 0.27);
    seat(b, 0.42, 0.42);
    // levers: gears, transfer case, hand brake
    for (base, top, knob) in [(Vec3::new(0.82, 0.64, -0.08), Vec3::new(0.62, 1.22, -0.14), 0.03f32), (Vec3::new(0.7, 0.64, 0.08), Vec3::new(0.58, 1.02, 0.1), 0.024), (Vec3::new(0.45, 0.64, -0.12), Vec3::new(0.3, 0.98, -0.16), 0.02)] {
        steel(b, 0.3, 0.35);
        b.cyl(base, top, 0.011, 0.009, 12, false, false);
        b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.22);
        b.ellipsoid(top, Vec3::splat(knob), 18, 12, |_| 0.0);
        // rubber gaiter where the lever goes through the floor
        b.mat(L_RUBBER, M_RUBBER, rgb(0.05, 0.05, 0.05), 0.0);
        let dirn = (top - base).normalize();
        for g in 0..4 {
            let f = g as f32 / 4.0;
            b.cyl(base + dirn * (0.04 + f * 0.09), base + dirn * (0.04 + (f + 0.25) * 0.09), 0.05 - f * 0.032, 0.036 - f * 0.024, 14, false, false);
        }
        dark(b);
        b.rbox(base + Vec3::Y * 0.02, Vec3::new(0.05, 0.03, 0.05), 0.02);
    }
    // pedals
    steel(b, 0.12, 0.5);
    for (z, w) in [(-0.68f32, 0.035f32), (-0.52, 0.04), (-0.36, 0.03)] {
        b.with(translate(1.08, 0.82, z) * Mat4::from_rotation_z(-0.6), |b| b.rbox(Vec3::ZERO, Vec3::new(0.012, 0.06, w), 0.006));
        b.cyl(Vec3::new(1.1, 0.85, z), Vec3::new(1.22, 1.05, z), 0.008, 0.008, 5, false, false);
    }
    // door cards: arm rest and window crank
    for s in [-1.0f32, 1.0] {
        interior(b);
        b.rbox(Vec3::new(0.45, 1.25, s * 0.99), Vec3::new(0.3, 0.03, 0.03), 0.012);
        steel(b, 0.5, 0.3);
        b.cyl(Vec3::new(0.75, 1.36, s * 1.0), Vec3::new(0.75, 1.36, s * 0.96), 0.02, 0.018, 18, false, true);
        b.cyl(Vec3::new(0.75, 1.36, s * 0.965), Vec3::new(0.69, 1.31, s * 0.965), 0.006, 0.006, 8, false, true);
        b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.25);
        b.cyl(Vec3::new(0.69, 1.31, s * 0.968), Vec3::new(0.69, 1.31, s * 0.93), 0.009, 0.011, 12, false, true);
        // door release lever in its chrome escutcheon
        steel(b, 0.75, 0.16);
        b.rbox(Vec3::new(0.3, 1.38, s * 0.995), Vec3::new(0.06, 0.022, 0.006), 0.005);
        b.tube(&[Vec3::new(0.34, 1.38, s * 0.99), Vec3::new(0.32, 1.38, s * 0.955), Vec3::new(0.25, 1.385, s * 0.95), Vec3::new(0.22, 1.385, s * 0.955)], &|_| 0.0065, 8, true);
    }
    // interior mirror and sun visors
    dark(b);
    b.rbox(Vec3::new(1.08, 2.13, 0.0), Vec3::new(0.012, 0.035, 0.11), 0.008);
    b.cyl(Vec3::new(1.09, 2.16, 0.0), Vec3::new(1.14, 2.22, 0.0), 0.006, 0.006, 6, false, false);
    b.mat(L_WHITE, M_METAL, rgb(0.97, 0.98, 0.99), 0.02);
    b.boxx(Vec3::new(1.0665, 2.13, 0.0), Vec3::new(0.001, 0.03, 0.103));
    interior_fittings(b);
    b.mat(L_CANVAS, M_DEFAULT, rgb(0.14, 0.13, 0.1), 0.0);
    for z in [-0.52f32, 0.42] {
        b.with(translate(1.02, 2.17, z) * Mat4::from_rotation_z(0.35), |b| b.rbox(Vec3::ZERO, Vec3::new(0.008, 0.07, 0.22), 0.006));
    }
}

/// What makes a cab lived in: trim, a radio, the heater, a fan on the dash, the driver's mug and thermos.
fn interior_fittings(b: &mut MeshBuilder) {
    use std::f32::consts::TAU;
    // plated strip along the edge of the dash, plated bezel round the instrument panel
    chrome(b);
    b.rbox(Vec3::new(1.006, 1.535, 0.0), Vec3::new(0.005, 0.006, 0.98), 0.004);
    b.rbox(Vec3::new(1.006, 1.345, 0.0), Vec3::new(0.005, 0.005, 0.98), 0.004);
    // ignition: plated barrel, key, a ring with a second key and a leather fob
    b.cyl(Vec3::new(1.012, 1.385, -0.86), Vec3::new(0.995, 1.385, -0.86), 0.014, 0.012, 16, false, true);
    steel(b, 0.6, 0.22);
    b.rbox(Vec3::new(0.975, 1.385, -0.86), Vec3::new(0.02, 0.011, 0.0015), 0.001);
    let ring: Vec<Vec3> = (0..=20).map(|i| {
        let a = i as f32 / 20.0 * TAU;
        Vec3::new(0.958, 1.37 + a.cos() * 0.014, -0.86 + a.sin() * 0.014)
    }).collect();
    b.tube(&ring, &|_| 0.0012, 5, false);
    b.with(translate(0.958, 1.335, -0.857) * Mat4::from_rotation_x(0.2), |b| b.rbox(Vec3::ZERO, Vec3::new(0.012, 0.022, 0.0012), 0.001));
    b.mat(L_LEATHER, M_DEFAULT, rgb(0.3, 0.12, 0.06), 0.0);
    b.with(translate(0.958, 1.325, -0.865) * Mat4::from_rotation_x(-0.25), |b| b.rbox(Vec3::ZERO, Vec3::new(0.003, 0.03, 0.013), 0.003));
    // the radio, slung under the dash: speaker slats, a lit dial, two knobs
    b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.032), 0.45);
    b.rbox(Vec3::new(1.07, 1.285, 0.14), Vec3::new(0.07, 0.05, 0.15), 0.01);
    chrome(b);
    b.rbox(Vec3::new(0.999, 1.285, 0.14), Vec3::new(0.003, 0.05, 0.15), 0.003);
    b.mat(L_WHITE, M_DEFAULT, rgb(0.012, 0.012, 0.012), 0.6);
    for k in 0..7 {
        b.rbox(Vec3::new(0.996, 1.256 + k as f32 * 0.008, 0.07), Vec3::new(0.003, 0.0022, 0.06), 0.001);
    }
    b.mat(L_WHITE, M_EMISSIVE, rgb(0.16, 0.11, 0.04), 0.4);
    b.rbox(Vec3::new(0.996, 1.305, 0.21), Vec3::new(0.002, 0.012, 0.055), 0.002);
    for z in [0.17f32, 0.25] {
        chrome(b);
        b.cyl(Vec3::new(0.998, 1.265, z), Vec3::new(0.975, 1.265, z), 0.013, 0.011, 16, false, true);
    }
    // the heater on the passenger side: a box with a round outlet and louvres, two hoses to the bulkhead
    dark(b);
    b.rbox(Vec3::new(1.1, 1.14, 0.58), Vec3::new(0.1, 0.11, 0.18), 0.02);
    chrome(b);
    b.with(translate(0.996, 1.14, 0.58) * Mat4::from_rotation_z(std::f32::consts::FRAC_PI_2), |b| b.lathe(&[(0.07, 0.0), (0.082, 0.004), (0.085, 0.012), (0.078, 0.016)], 28, false));
    b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.5);
    for k in -3..=3 {
        let y = 1.14 + k as f32 * 0.02;
        let hw = (0.07f32 * 0.07 - (k as f32 * 0.02).powi(2)).max(0.0).sqrt();
        b.with(translate(0.992, y, 0.58) * Mat4::from_rotation_z(0.5), |b| b.rbox(Vec3::ZERO, Vec3::new(0.008, 0.0015, hw), 0.001));
    }
    rubber(b);
    for z in [0.5f32, 0.66] {
        b.tube(&smooth3(&[Vec3::new(1.12, 1.25, z), Vec3::new(1.16, 1.33, z), Vec3::new(1.22, 1.36, z)], 4), &|_| 0.016, 10, false);
    }
    // a little fan on the dash, in its wire cage
    dark(b);
    let fc = Vec3::new(1.1, 1.66, 0.3);
    b.cyl(Vec3::new(1.1, 1.56, 0.3), Vec3::new(1.1, 1.575, 0.3), 0.04, 0.034, 20, false, true);
    b.cyl(Vec3::new(1.1, 1.575, 0.3), fc - Vec3::Y * 0.02, 0.008, 0.008, 8, false, false);
    b.ellipsoid(fc + Vec3::X * 0.02, Vec3::new(0.03, 0.022, 0.022), 14, 10, |_| 0.0);
    steel(b, 0.7, 0.2);
    for k in 0..3 {
        let a = k as f32 / 3.0 * TAU + 0.4;
        b.with(Mat4::from_translation(fc - Vec3::X * 0.012) * Mat4::from_rotation_x(a) * translate(0.0, 0.032, 0.0) * Mat4::from_rotation_y(0.5), |b| b.rbox(Vec3::ZERO, Vec3::new(0.0012, 0.028, 0.016), 0.001));
    }
    for (x, r) in [(-0.03f32, 0.045f32), (-0.022, 0.066), (-0.006, 0.074), (0.012, 0.066)] {
        let c: Vec<Vec3> = (0..=28).map(|i| {
            let a = i as f32 / 28.0 * TAU;
            fc + Vec3::new(x, a.cos() * r, a.sin() * r)
        }).collect();
        b.tube(&c, &|_| 0.0013, 4, false);
    }
    for k in 0..12 {
        let a = k as f32 / 12.0 * TAU;
        let d = Vec3::new(0.0, a.cos(), a.sin());
        b.tube(&[fc + Vec3::new(-0.032, 0.0, 0.0) + d * 0.012, fc + Vec3::new(-0.03, 0.0, 0.0) + d * 0.045, fc + Vec3::new(-0.022, 0.0, 0.0) + d * 0.066, fc + Vec3::new(-0.006, 0.0, 0.0) + d * 0.074, fc + Vec3::new(0.012, 0.0, 0.0) + d * 0.066], &|_| 0.0011, 4, false);
    }
    // an enamel mug and a folded map on the dash top, a thermos on the bench
    b.mat(L_WHITE, M_DEFAULT, rgb(0.82, 0.82, 0.78), 0.18);
    b.with(translate(1.13, 1.562, 0.72), |b| {
        b.lathe(&[(0.0, 0.0), (0.036, 0.0), (0.04, 0.006), (0.042, 0.085), (0.039, 0.085), (0.037, 0.008), (0.0, 0.008)], 28, false);
        let handle: Vec<Vec3> = (0..=10).map(|i| {
            let a = (i as f32 / 10.0 - 0.5) * 3.0;
            Vec3::new(0.0, 0.045 + a.sin() * 0.026, 0.042 + a.cos() * 0.022)
        }).collect();
        b.tube(&handle, &|_| 0.0045, 8, false);
    });
    b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.035, 0.06), 0.25);
    b.with(translate(1.13, 1.562 + 0.0855, 0.72), |b| b.lathe(&[(0.0385, 0.0), (0.0425, 0.0), (0.0425, 0.003), (0.0385, 0.003)], 28, false));
    b.mat(L_CANVAS, M_DEFAULT, rgb(0.62, 0.58, 0.46), 0.0);
    b.with(translate(1.12, 1.566, 0.5) * Mat4::from_rotation_y(0.3), |b| {
        b.rbox(Vec3::ZERO, Vec3::new(0.07, 0.004, 0.11), 0.003);
        b.with(translate(0.0, 0.007, 0.004) * Mat4::from_rotation_y(0.05), |b| b.rbox(Vec3::ZERO, Vec3::new(0.068, 0.003, 0.108), 0.002));
    });
    b.with(translate(0.3, 1.19, 0.62) * Mat4::from_rotation_z(1.45) * Mat4::from_rotation_x(0.3), |b| {
        b.mat(L_PAINT, M_PAINT, rgb(0.05, 0.16, 0.1), 0.35);
        b.lathe(&[(0.0, 0.0), (0.046, 0.0), (0.048, 0.01), (0.048, 0.24), (0.04, 0.262)], 28, false);
        chrome(b);
        b.lathe(&[(0.04, 0.262), (0.041, 0.33), (0.036, 0.342), (0.0, 0.344)], 28, false);
    });
    // a fire extinguisher clipped to the passenger kick panel
    b.with(translate(0.98, 0.92, 0.9), |b| {
        b.mat(L_PAINT, M_PAINT, rgb(0.5, 0.03, 0.02), 0.3);
        b.lathe(&[(0.0, 0.0), (0.05, 0.004), (0.054, 0.02), (0.054, 0.3), (0.04, 0.34), (0.02, 0.36)], 24, false);
        b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.4);
        b.cyl(Vec3::new(0.0, 0.36, 0.0), Vec3::new(0.0, 0.4, 0.0), 0.018, 0.016, 12, false, true);
        b.tube(&smooth3(&[Vec3::new(0.0, 0.39, 0.0), Vec3::new(-0.04, 0.4, 0.0), Vec3::new(-0.065, 0.33, 0.0), Vec3::new(-0.065, 0.2, 0.0)], 4), &|_| 0.008, 8, true);
        steel(b, 0.5, 0.3);
        for y in [0.08f32, 0.26] {
            b.lathe(&[(0.056, y - 0.012), (0.058, y), (0.056, y + 0.012)], 24, false);
        }
    });
    // the dome lamp, and grab handles over the doors
    b.mat(L_WHITE, M_DEFAULT, rgb(0.7, 0.68, 0.6), 0.25);
    b.with(translate(0.42, 2.262, 0.0) * Mat4::from_rotation_x(std::f32::consts::PI), |b| b.lathe(&[(0.062, 0.0), (0.058, 0.012), (0.04, 0.024), (0.0, 0.028)], 24, false));
    chrome(b);
    b.with(translate(0.42, 2.262, 0.0) * Mat4::from_rotation_x(std::f32::consts::PI), |b| b.lathe(&[(0.07, -0.002), (0.072, 0.004), (0.064, 0.008)], 24, false));
    for s in [-1.0f32, 1.0] {
        b.tube(&smooth3(&[Vec3::new(0.2, 2.2, s * 0.96), Vec3::new(0.24, 2.16, s * 0.9), Vec3::new(0.5, 2.16, s * 0.9), Vec3::new(0.54, 2.2, s * 0.96)], 5), &|_| 0.009, 10, false);
    }
    // quilting on the seats: rolls across the back and the cushion, piping round the edge
    b.mat(L_LEATHER, M_DEFAULT, rgb(0.46, 0.38, 0.32), 0.0);
    b.uv_scale = 1.5;
    for (z, hw) in [(-0.52f32, 0.27f32), (0.42, 0.42)] {
        for k in 0..5 {
            let y = 1.2 + k as f32 * 0.125;
            let x = -0.04 + 0.068 - (y - 1.47) * 0.14;
            b.loft(&[(Vec3::new(x, y, z - hw + 0.02), 0.001, 0.001), (Vec3::new(x, y, z - hw + 0.05), 0.026, 0.058), (Vec3::new(x, y, z), 0.03, 0.06), (Vec3::new(x, y, z + hw - 0.05), 0.026, 0.058), (Vec3::new(x, y, z + hw - 0.02), 0.001, 0.001)], Vec3::X, 14, 16);
        }
        for k in 0..4 {
            let x = 0.1 + k as f32 * 0.125;
            b.loft(&[(Vec3::new(x, 1.13, z - hw + 0.02), 0.001, 0.001), (Vec3::new(x, 1.13, z - hw + 0.05), 0.058, 0.024), (Vec3::new(x, 1.135, z), 0.06, 0.028), (Vec3::new(x, 1.13, z + hw - 0.05), 0.058, 0.024), (Vec3::new(x, 1.13, z + hw - 0.02), 0.001, 0.001)], Vec3::X, 14, 16);
        }
    }
    // a pennant hanging from the mirror
    b.mat(L_CANVAS, M_DEFAULT, rgb(0.5, 0.04, 0.04), 0.0);
    b.with(translate(1.07, 2.02, 0.03) * Mat4::from_rotation_y(std::f32::consts::FRAC_PI_2), |b| b.extrude(&[Vec2::new(-0.045, 0.07), Vec2::new(0.045, 0.07), Vec2::new(0.0, -0.07)], 0.002));
    b.mat(L_WHITE, M_DEFAULT, rgb(0.7, 0.55, 0.12), 0.4);
    b.cyl(Vec3::new(1.07, 2.09, 0.03), Vec3::new(1.07, 2.1, 0.03), 0.0025, 0.0025, 5, false, false);
}

fn build_bed(b: &mut MeshBuilder) {
    let (x0, x1) = (-3.95f32, -1.15f32);
    let hw = 1.22;
    let floor = 1.0;
    let side_h = 0.62;
    dark(b);
    for s in [-1.0f32, 1.0] {
        b.rbox(Vec3::new((x0 + x1) * 0.5, 0.66, s * 0.45), Vec3::new((x1 - x0) * 0.5, 0.085, 0.05), 0.01);
    }
    let mut x = x0 + 0.15;
    while x < x1 {
        b.rbox(Vec3::new(x, 0.845, 0.0), Vec3::new(0.045, 0.095, hw), 0.01);
        x += 0.66;
    }
    // the bed sits on its own timber sub-frame: deep side sills, bearers on the chassis rails
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.3, 0.26, 0.21), 0.0);
    b.uv_scale = 1.15;
    for s in [-1.0f32, 1.0] {
        let st = b.mesh.verts.len();
        b.rbox(Vec3::new((x0 + x1) * 0.5, 0.85, s * (hw - 0.05)), Vec3::new((x1 - x0) * 0.5, 0.12, 0.045), 0.012);
        b.rbox(Vec3::new((x0 + x1) * 0.5, 0.82, s * 0.45), Vec3::new((x1 - x0) * 0.5, 0.08, 0.06), 0.012);
        grain_along(&mut b.mesh, st, 0, 0.5, Vec2::new(0.3 + s * 0.2, 0.1));
    }
    for x in [x0 + 0.02, x1 - 0.02] {
        let st = b.mesh.verts.len();
        b.rbox(Vec3::new(x, 0.85, 0.0), Vec3::new(0.04, 0.12, hw - 0.02), 0.012);
        grain_along(&mut b.mesh, st, 2, 0.5, Vec2::new(x * 0.37, 0.6));
    }
    // toolbox on the left, between the cab and the bogie
    dark(b);
    b.rbox(Vec3::new(-0.72, 0.52, -0.98), Vec3::new(0.3, 0.2, 0.2), 0.02);
    steel(b, 0.3, 0.4);
    b.rbox(Vec3::new(-0.72, 0.6, -1.185), Vec3::new(0.05, 0.025, 0.008), 0.004);
    // floor: boards laid lengthways, each its own shade and none level with its neighbour
    {
        let nbd = 9;
        let bw = 2.0 * hw / nbd as f32;
        let mut r2 = Rng::new(17);
        for k in 0..nbd {
            let z = -hw + bw * (k as f32 + 0.5);
            let g = r2.range(0.78, 1.08);
            b.mat(L_PLANKS, M_DEFAULT, rgb(0.5 * g, 0.44 * g, 0.36 * g), 0.0);
            b.uv_scale = 0.95;
            b.uv_off = Vec2::new(r2.f(), r2.f());
            let st = b.mesh.verts.len();
            b.rbox(Vec3::new((x0 + x1) * 0.5, floor - 0.03 + r2.range(-0.004, 0.004), z), Vec3::new((x1 - x0) * 0.5, 0.03, bw * 0.5 - 0.004), 0.004);
            grain_along(&mut b.mesh, st, 0, 0.5, Vec2::new(r2.f(), r2.f()));
        }
        b.uv_off = Vec2::ZERO;
        // iron straps across the boards, coach bolts through them
        steel(b, 0.14, 0.55);
        for x in [x0 + 0.35, (x0 + x1) * 0.5, x1 - 0.35] {
            b.rbox(Vec3::new(x, floor + 0.003, 0.0), Vec3::new(0.03, 0.004, hw - 0.03), 0.002);
            for k in 0..nbd {
                let z = -hw + bw * (k as f32 + 0.5);
                b.cyl(Vec3::new(x, floor + 0.004, z), Vec3::new(x, floor + 0.013, z), 0.012, 0.009, 6, false, true);
            }
        }
        // corner irons on the sub-frame, and the rope hooks along the sills
        for sx in [x0 + 0.03, x1 - 0.03] {
            for sz in [-1.0f32, 1.0] {
                b.rbox(Vec3::new(sx, 0.85, sz * (hw - 0.002)), Vec3::new(0.09, 0.1, 0.006), 0.004);
                for (dx, dy) in [(-0.05f32, 0.06f32), (0.05, 0.06), (-0.05, -0.06), (0.05, -0.06)] {
                    b.cyl(Vec3::new(sx + dx, 0.85 + dy, sz * (hw + 0.004)), Vec3::new(sx + dx, 0.85 + dy, sz * (hw + 0.014)), 0.01, 0.008, 6, false, true);
                }
            }
        }
        for sz in [-1.0f32, 1.0] {
            let mut x = x0 + 0.4;
            while x < x1 - 0.2 {
                let hook: Vec<Vec3> = (0..=6).map(|j| {
                    let a = j as f32 / 6.0 * 3.6 - 0.3;
                    Vec3::new(x, 0.8 - 0.035 + a.cos() * 0.03, sz * (hw + 0.03 + a.sin() * 0.03))
                }).collect();
                b.tube(&hook, &|_| 0.007, 5, false);
                x += 0.55;
            }
        }
    }
    let green = [0.2f32, 0.27, 0.19];
    let mut rng = Rng::new(91);
    let board = |b: &mut MeshBuilder, c: Vec3, h: Vec3, rng: &mut Rng| {
        let k = rng.range(0.85, 1.08);
        b.mat(L_PAINTED, M_DEFAULT, rgb(green[0] * k, green[1] * k, green[2] * k), 0.0);
        b.uv_scale = 0.55;
        b.uv_off = Vec2::new(rng.f(), rng.f());
        let start = b.mesh.verts.len();
        let c = c + Vec3::new(0.0, rng.range(-0.004, 0.004), 0.0) + if h.x > h.z { Vec3::new(0.0, 0.0, rng.range(-0.004, 0.004)) } else { Vec3::new(rng.range(-0.004, 0.004), 0.0, 0.0) };
        b.rbox(c, h, 0.008);
        // (the paint's grooves run along the board, not across it, whichever way the face looks)
        grain_along(&mut b.mesh, start, if h.x > h.z { 0 } else { 2 }, 0.55, Vec2::new(rng.f(), rng.f()));
        b.uv_off = Vec2::ZERO;
    };
    for s in [-1.0f32, 1.0] {
        for k in 0..3 {
            let y = floor + 0.105 + k as f32 * 0.205;
            board(b, Vec3::new((x0 + x1) * 0.5, y, s * (hw - 0.02)), Vec3::new((x1 - x0) * 0.5 - 0.02, 0.098, 0.022), &mut rng);
        }
        dark(b);
        let mut x = x0 + 0.06;
        while x <= x1 + 0.01 {
            b.rbox(Vec3::new(x, floor + side_h * 0.5 - 0.04, s * (hw + 0.014)), Vec3::new(0.035, side_h * 0.5 + 0.05, 0.018), 0.006);
            x += (x1 - x0 - 0.12) / 4.0;
        }
        steel(b, 0.2, 0.5);
        for x in [x0 + 0.5, (x0 + x1) * 0.5, x1 - 0.5] {
            b.rbox(Vec3::new(x, floor + 0.01, s * (hw + 0.022)), Vec3::new(0.05, 0.03, 0.02), 0.008);
        }
    }
    for k in 0..3 {
        let y = floor + 0.105 + k as f32 * 0.205;
        board(b, Vec3::new(x0 + 0.02, y, 0.0), Vec3::new(0.022, 0.098, hw - 0.04), &mut rng);
    }
    for k in 0..5 {
        let y = floor + 0.105 + k as f32 * 0.205;
        board(b, Vec3::new(x1 - 0.02, y, 0.0), Vec3::new(0.022, 0.098, hw - 0.04), &mut rng);
    }
    dark(b);
    for z in [-hw + 0.1, -0.4, 0.4, hw - 0.1] {
        b.rbox(Vec3::new(x0 - 0.01, floor + side_h * 0.5 - 0.04, z), Vec3::new(0.016, side_h * 0.5 + 0.04, 0.035), 0.006);
    }
    for z in [-hw + 0.06, 0.0, hw - 0.06] {
        b.rbox(Vec3::new(x1 + 0.01, floor + 0.5, z), Vec3::new(0.016, 0.55, 0.035), 0.006);
    }
    // coach bolts through every stake
    steel(b, 0.2, 0.5);
    for s in [-1.0f32, 1.0] {
        let mut x = x0 + 0.06;
        while x <= x1 + 0.01 {
            for k in 0..3 {
                let y = floor + 0.105 + k as f32 * 0.205;
                b.cyl(Vec3::new(x, y, s * (hw + 0.03)), Vec3::new(x, y, s * (hw + 0.04)), 0.012, 0.009, 6, false, true);
            }
            x += (x1 - x0 - 0.12) / 4.0;
        }
    }
    for z in [-hw + 0.1, -0.4, 0.4, hw - 0.1] {
        for k in 0..3 {
            let y = floor + 0.105 + k as f32 * 0.205;
            b.cyl(Vec3::new(x0 - 0.024, y, z), Vec3::new(x0 - 0.034, y, z), 0.012, 0.009, 6, false, true);
        }
    }
    // the boards drop: strap hinges at the foot of every stake, their barrels on the sill; at each rear corner
    // two hook latches that hold tailboard to side, every one with its pin on a short chain
    for s in [-1.0f32, 1.0] {
        let mut x = x0 + 0.06;
        while x <= x1 + 0.01 {
            steel(b, 0.16, 0.5);
            b.cyl(Vec3::new(x - 0.075, floor - 0.012, s * (hw + 0.04)), Vec3::new(x + 0.075, floor - 0.012, s * (hw + 0.04)), 0.019, 0.019, 8, true, true);
            b.boxx(Vec3::new(x, floor - 0.075, s * (hw + 0.012)), Vec3::new(0.06, 0.05, 0.008));
            steel(b, 0.3, 0.45);
            b.cyl(Vec3::new(x - 0.085, floor - 0.012, s * (hw + 0.04)), Vec3::new(x + 0.085, floor - 0.012, s * (hw + 0.04)), 0.008, 0.008, 6, true, true);
            x += (x1 - x0 - 0.12) / 4.0;
        }
        for y in [floor + 0.105, floor + 0.515] {
            let zc = s * (hw + 0.004);
            steel(b, 0.14, 0.5);
            // the plate on the side board, the hook that reaches round the corner, the staple it bites on
            b.boxx(Vec3::new(x0 + 0.2, y, s * (hw + 0.005)), Vec3::new(0.075, 0.026, 0.006));
            let hook = smooth3(&[Vec3::new(x0 + 0.2, y, zc + s * 0.012), Vec3::new(x0 + 0.02, y, zc + s * 0.046), Vec3::new(x0 - 0.045, y, zc + s * 0.03), Vec3::new(x0 - 0.045, y, zc - s * 0.05), Vec3::new(x0 - 0.02, y, zc - s * 0.07)], 3);
            b.tube(&hook, &|_| 0.009, 6, true);
            b.boxx(Vec3::new(x0 - 0.02, y, zc - s * 0.085), Vec3::new(0.012, 0.03, 0.02));
            // the pin, and its chain hanging in a loop from the board above
            steel(b, 0.4, 0.4);
            b.cyl(Vec3::new(x0 + 0.27, y + 0.045, s * (hw + 0.018)), Vec3::new(x0 + 0.27, y - 0.05, s * (hw + 0.018)), 0.007, 0.005, 6, true, true);
            let chain: Vec<Vec3> = (0..=8)
                .map(|k| {
                    let t = k as f32 / 8.0;
                    Vec3::new(lerp(x0 + 0.27, x0 + 0.4, t), y + 0.045 - 0.07 * (1.0 - (t * 2.0 - 1.0).powi(2)) + 0.04 * t, s * (hw + 0.012 + 0.004 * (k % 2) as f32))
                })
                .collect();
            b.tube(&chain, &|_| 0.004, 4, false);
        }
    }
    for z in [-hw + 0.1, -0.4, 0.4, hw - 0.1] {
        steel(b, 0.16, 0.5);
        b.cyl(Vec3::new(x0 - 0.03, floor - 0.012, z - 0.075), Vec3::new(x0 - 0.03, floor - 0.012, z + 0.075), 0.019, 0.019, 8, true, true);
        b.boxx(Vec3::new(x0 - 0.01, floor - 0.075, z), Vec3::new(0.008, 0.05, 0.06));
    }
    // what is written on it: the owner and the fleet number stencilled on the sides, the load and the tyre
    // pressure, the registration again by hand on the tailboard, a speed disc
    for s in [-1.0f32, 1.0] {
        let (zz, r) = (s * (hw + 0.012), Vec3::new(s, 0.0, 0.0));
        b.decal(decal::OWNER, Vec3::new(-1.545, floor + 0.515, zz), r * 0.27, Vec3::new(0.0, 0.027, 0.0), 0.7);
        b.decal(decal::FLEET, Vec3::new(-3.555, floor + 0.31, zz), r * 0.2, Vec3::new(0.0, 0.066, 0.0), 0.7);
        b.decal(decal::MAX_LOAD, Vec3::new(-2.885, floor + 0.31, zz), r * 0.2, Vec3::new(0.0, 0.066, 0.0), 0.7);
        b.decal(decal::PRESSURE, Vec3::new(-2.215, floor + 0.105, zz), r * 0.11, Vec3::new(0.0, 0.055, 0.0), 0.7);
    }
    b.decal(decal::TAIL_NUMBER, Vec3::new(x0 - 0.0115, floor + 0.31, 0.0), Vec3::new(0.0, 0.0, 0.34), Vec3::new(0.0, 0.057, 0.0), 0.7);
    b.decal(decal::SPEED_DISC, Vec3::new(x0 - 0.0115, floor + 0.31, 0.76), Vec3::new(0.0, 0.0, 0.11), Vec3::new(0.0, 0.11, 0.0), 0.5);
    // the depot's legend on both cab doors
    for s in [-1.0f32, 1.0] {
        b.decal(decal::DOOR_LEGEND, Vec3::new(0.5, 0.9, s * 1.0625), Vec3::new(s * 0.36, 0.0, 0.0), Vec3::new(0.0, 0.03, 0.0), 0.7);
    }
    // the maker's plate, riveted to the toolbox
    b.decal(decal::DATA_PLATE, Vec3::new(-0.72, 0.62, -1.1825), Vec3::new(-0.07, 0.0, 0.0), Vec3::new(0.0, 0.035, 0.0), 0.35);
    // mudguards over the bogie
    for s in [-1.0f32, 1.0] {
        dark(b);
        b.grid(
            16,
            1,
            s > 0.0,
            |u, v| {
                let x = lerp(-0.75, -3.8, u);
                let drop = smoothstep(0.82, 1.0, (u - 0.5).abs() * 2.0) * 0.22;
                Vec3::new(x, 0.84 - drop, s * lerp(TRACK_HALF - 0.3, TRACK_HALF + 0.26, v))
            },
            |u, v| Vec2::new(u * 3.0, v),
        );
    }
    // the load itself is simulated separately (see debris.rs)
}

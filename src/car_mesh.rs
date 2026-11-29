//! The small family saloon that stands about the town: a three-box body of the 1960s with a low fin on each
//! rear wing, a face of chrome bars, thin pillars and a lot of glass. Three of them, as the model changed over
//! the years: two round lamps and upright tail lamps, then square lamps and lamps laid on their side, and one
//! with four lamps and a rack on its roof.
//!
//! The body is skinned over sections taken along the car, so its lines run from nose to tail unbroken; the wheel
//! openings are cut into the same skin. Centred on its collider (half extents 2.0 x 0.7 x 0.8), nose at +x.
use crate::mesh::*;
use crate::render::ModelDesc;
use crate::texgen::*;
use crate::util::{lerp, smoothstep};
use glam::{Mat4, Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The ground, in the model's frame.
const Y0: f32 = -0.7;
/// Axles, wheel radius, half the track.
const XF: f32 = 1.27;
const XR: f32 = -1.13;
const WR: f32 = 0.305;
const ZT: f32 = 0.625;
/// Radii of the wheel openings; the rear one is cut off flat, half hiding the wheel.
const AF: f32 = 0.375;
const AR: f32 = 0.37;
const AR_TOP: f32 = 0.615;
/// Waist, and where the bonnet ends and the boot begins.
const BELT: f32 = 0.94;
const SCUT: f32 = 0.60;
const BACK: f32 = -1.30;
/// The glass: foot and head of the side panes (height, half width).
const YB: f32 = 0.946;
const YR: f32 = 1.385;
const ZB: f32 = 0.69;
const ZR: f32 = 0.575;

fn half_w(x: f32) -> f32 {
    0.775 - 0.045 * smoothstep(1.1, 2.0, x) - 0.035 * smoothstep(-1.2, -2.0, x)
}
/// Top of the wings: it falls a little to the nose, and stays high to the tail, where it is the fin.
fn crest(x: f32) -> f32 {
    BELT - 0.045 * smoothstep(0.7, 2.0, x) - 0.012 * smoothstep(-1.3, -2.0, x)
}
/// Bonnet and boot lid along the middle of the car.
fn deck(x: f32) -> f32 {
    if x > 0.0 { BELT + 0.005 - 0.06 * smoothstep(0.6, 2.0, x) } else { BELT - 0.012 - 0.05 * smoothstep(-1.3, -2.0, x) }
}
/// Height of the wheel opening at `x` (0 where the flank is whole).
fn arch(x: f32) -> f32 {
    let f = |xc: f32, r: f32, top: f32| {
        let d = x - xc;
        if d.abs() < r { (WR + (r * r - d * d).sqrt()).min(top) } else { 0.0 }
    };
    f(XF, AF, 9.0).max(f(XR, AR, AR_TOP))
}
/// The nose leans forward a little and the fins rake back: how far a point at height `y` is moved along the car.
fn lean(x: f32, y: f32) -> f32 {
    (y - 0.55) * (0.05 * smoothstep(1.55, 2.0, x) - 0.09 * smoothstep(-1.55, -2.0, x))
}
fn at(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3::new(x + lean(x, y), Y0 + y, z)
}
/// The nose and tail panels, at height `y`.
fn nose_x(y: f32) -> f32 {
    2.005 + 0.05 * (y - 0.55)
}
fn tail_x(y: f32) -> f32 {
    -2.005 - 0.09 * (y - 0.55)
}

/// Half a section of the body at `x`, from under the sill up the flank, over the wing and in to the middle:
/// (half width, height). `ins` draws the section in, to round the ends of the car.
fn half_section(x: f32, ins: f32) -> [(f32, f32); 14] {
    let (h, c, d) = (half_w(x), crest(x), deck(x));
    let mut s = [
        (h - 0.10, 0.25),
        (h - 0.035, 0.262),
        (h - 0.012, 0.30),
        (h - 0.004, 0.42),
        (h, 0.58),
        (h - 0.003, 0.72),
        (h - 0.012, c - 0.10),
        (h - 0.03, c - 0.035),
        (h - 0.062, c - 0.007),
        (h - 0.10, c),
        (h - 0.16, lerp(c, d, 0.7)),
        (h - 0.27, d),
        (0.3, d + 0.012),
        (0.0, d + 0.016),
    ];
    // the wheel opening: the flank stops at its edge and turns in
    let a = arch(x);
    for p in s.iter_mut().take(7) {
        p.1 = p.1.max(a);
    }
    if ins > 0.0 {
        for p in s.iter_mut() {
            p.0 *= (h - ins) / h;
            p.1 = 0.6 + (p.1 - 0.6) * (1.0 - ins / 0.45);
        }
    }
    s
}
fn section(x: f32, ins: f32) -> Vec<Vec3> {
    let h = half_section(x, ins);
    (0..27).map(|j| if j < 14 { at(x, h[j].1, h[j].0) } else { at(x, h[26 - j].1, -h[26 - j].0) }).collect()
}
/// How far out the flank stands at height `y`.
fn flank_z(x: f32, y: f32) -> f32 {
    let s = half_section(x, 0.0);
    for k in 2..9 {
        if y <= s[k + 1].1 {
            return lerp(s[k].0, s[k + 1].0, ((y - s[k].1) / (s[k + 1].1 - s[k].1).max(1e-4)).clamp(0.0, 1.0));
        }
    }
    s[9].0
}
/// Height of the bonnet or boot lid at `z`.
fn deck_y(x: f32, z: f32) -> f32 {
    let s = half_section(x, 0.0);
    let z = z.abs();
    for k in 9..13 {
        if z >= s[k + 1].0 {
            return lerp(s[k].1, s[k + 1].1, ((s[k].0 - z) / (s[k].0 - s[k + 1].0).max(1e-4)).clamp(0.0, 1.0));
        }
    }
    s[13].1
}
/// Half width of the glasshouse at height `y`: the panes lean in towards the roof.
fn pane_z(y: f32) -> f32 {
    lerp(ZB, ZR, (y - YB) / (YR - YB))
}

/// A skin over rows of points (each row one section; all the same length). The normals are those of the faces
/// round each point, so a sharp turn in the sections is a crease and a slow one a curve. `keep` leaves faces out.
fn skin(b: &mut MeshBuilder, rows: &[Vec<Vec3>], keep: &dyn Fn(usize, usize) -> bool) {
    let (n, m) = (rows.len(), rows[0].len());
    let mut nrm = vec![Vec3::ZERO; n * m];
    let mut faces = Vec::new();
    for i in 0..n - 1 {
        for j in 0..m - 1 {
            if !keep(i, j) {
                continue;
            }
            let f = (rows[i + 1][j + 1] - rows[i][j]).cross(rows[i][j + 1] - rows[i + 1][j]);
            if f.length_squared() < 1e-14 {
                continue;
            }
            for k in [i * m + j, (i + 1) * m + j, (i + 1) * m + j + 1, i * m + j + 1] {
                nrm[k] += f;
            }
            faces.push((i, j));
        }
    }
    let base = b.mesh.verts.len() as u32;
    for (i, row) in rows.iter().enumerate() {
        let mut arc = 0.0;
        for j in 0..m {
            if j > 0 {
                arc += (row[j] - row[j - 1]).length();
            }
            b.v(row[j], nrm[i * m + j].normalize_or(Vec3::Y), Vec2::new(row[j].x, arc));
        }
    }
    for (i, j) in faces {
        let a = base + (i * m + j) as u32;
        b.quad_idx(a, a + m as u32, a + m as u32 + 1, a + 1);
    }
}
/// A flat quad that faces towards `to`, whatever order its corners come in.
fn quad_to(b: &mut MeshBuilder, p: [Vec3; 4], to: Vec3) {
    if (p[1] - p[0]).cross(p[3] - p[0]).dot(to) >= 0.0 { b.quad(p[0], p[1], p[2], p[3]) } else { b.quad(p[3], p[2], p[1], p[0]) }
}
/// A flat plate: the quad `p` is its outer face (towards `out`), `t` its thickness.
fn plate(b: &mut MeshBuilder, p: [Vec3; 4], out: Vec3, t: f32) {
    let p = if (p[1] - p[0]).cross(p[3] - p[0]).dot(out) >= 0.0 { p } else { [p[3], p[2], p[1], p[0]] };
    let n = (p[1] - p[0]).cross(p[3] - p[0]).normalize_or_zero();
    let q = p.map(|v| v - n * t);
    b.quad(p[0], p[1], p[2], p[3]);
    b.quad(q[3], q[2], q[1], q[0]);
    for i in 0..4 {
        let j = (i + 1) % 4;
        b.quad(p[j], p[i], q[i], q[j]);
    }
}

fn chrome(b: &mut MeshBuilder) {
    b.mat(L_WHITE, M_METAL, rgb(0.86, 0.86, 0.88), 0.12);
    b.uv_scale = 1.0;
}
fn black(b: &mut MeshBuilder) {
    b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.022), 0.75);
    b.uv_scale = 1.0;
}

/// One wheel: a narrow cross-ply tyre with the maker's lettering, a painted steel wheel, a chromed hub cap.
fn wheel(b: &mut MeshBuilder, x: f32, s: f32, rim: [u8; 4]) {
    b.with(translate(x, Y0 + WR, s * ZT) * Mat4::from_rotation_x(s * FRAC_PI_2), |b| {
        b.mat(L_RUBBER, M_RUBBER, rgb(0.045, 0.045, 0.047), 0.0);
        b.uv_scale = 2.0;
        b.lathe(&[(0.185, -0.07), (0.25, -0.086), (0.285, -0.078), (0.301, -0.05), (0.305, -0.02), (0.305, 0.02), (0.301, 0.05), (0.285, 0.078), (0.25, 0.086), (0.185, 0.07)], 32, false);
        // ribs of the tread
        for y in [-0.045f32, -0.015, 0.015, 0.045] {
            b.lathe(&[(0.303, y - 0.009), (0.3085, y - 0.006), (0.3085, y + 0.006), (0.303, y + 0.009)], 32, false);
        }
        b.mat(L_DECALS, M_RUBBER, rgb(0.045, 0.045, 0.047), 0.0);
        b.uv_scale = 1.0;
        b.grid(
            64,
            1,
            true,
            |u, v| {
                let (a, rr) = (u * TAU, lerp(0.279, 0.236, v));
                Vec3::new(a.cos() * rr, 0.0808 + (0.285 - rr) * 0.2, a.sin() * rr)
            },
            |u, v| Vec2::new(u * 2.0, v * decal::TYRE_V),
        );
        // the wheel: a dished disc with slots, its rim, and the cap sprung on to it
        b.mat(L_PAINT, M_PAINT, rim, 0.4);
        b.uv_scale = 1.0;
        b.lathe(&[(0.19, 0.068), (0.196, 0.078), (0.186, 0.082), (0.176, 0.066), (0.168, 0.04), (0.12, 0.03), (0.0, 0.03)], 28, false);
        chrome(b);
        b.lathe(&[(0.128, 0.03), (0.126, 0.047), (0.11, 0.058), (0.06, 0.068), (0.0, 0.071)], 24, false);
        black(b);
        for k in 0..8 {
            let a = k as f32 / 8.0 * TAU;
            b.rbox(Vec3::new(a.cos() * 0.148, 0.036, a.sin() * 0.148), Vec3::new(0.012, 0.003, 0.012), 0.003);
        }
    });
}

/// The saloon and its glass. `variant` 0: two round lamps, upright tail lamps; 1: square lamps, tail lamps on
/// their side; 2: four round lamps and a roof rack.
pub fn saloon(variant: u8) -> (ModelDesc, Mesh) {
    let variant = variant % 3;
    let mut b = MeshBuilder::new();
    let mut g = MeshBuilder::new();
    let col = [rgb(0.72, 0.68, 0.55), rgb(0.6, 0.17, 0.07), rgb(0.27, 0.4, 0.4)][variant as usize];
    let trim = [rgb(0.42, 0.13, 0.1), rgb(0.33, 0.3, 0.26), rgb(0.5, 0.42, 0.3)][variant as usize];
    let paint = |b: &mut MeshBuilder| {
        b.mat(L_PAINT, M_PAINT, col, 0.0);
        b.uv_scale = 0.7;
    };

    // ------------------------------------------------------------------ the shell
    // sections along the car: close together round the wheel openings and at the rounded ends
    let mut xs: Vec<(f32, f32)> = (0..=90).map(|i| (-1.93 + 3.86 * i as f32 / 90.0, 0.0)).collect();
    for (xc, r) in [(XF, AF), (XR, AR)] {
        xs.retain(|s| (s.0 - xc).abs() > r + 0.012);
        xs.extend((0..=20).map(|k| (xc - r * (k as f32 / 20.0 * PI).cos(), 0.0)));
    }
    for k in 1..=5 {
        let th = k as f32 / 5.0 * FRAC_PI_2;
        xs.push((1.93 + 0.075 * th.sin(), 0.075 * (1.0 - th.cos())));
        xs.push((-1.93 - 0.075 * th.sin(), 0.075 * (1.0 - th.cos())));
    }
    xs.sort_by(|a, b| a.0.total_cmp(&b.0));
    let rows: Vec<Vec<Vec3>> = xs.iter().map(|s| section(s.0, s.1)).collect();
    paint(&mut b);
    // (between the bonnet and the boot the top is open: the glasshouse stands there)
    skin(&mut b, &rows, &|i, j| !(9..17).contains(&j) || {
        let xm = (xs[i].0 + xs[i + 1].0) * 0.5;
        xm > SCUT || xm < BACK
    });
    // nose and tail panels
    for (row, s) in [(&rows[rows.len() - 1], 1.0f32), (&rows[0], -1.0)] {
        let cx = row.iter().map(|p| p.x).sum::<f32>() / row.len() as f32;
        let c = b.v(Vec3::new(cx, Y0 + 0.6, 0.0), Vec3::X * s, Vec2::ZERO);
        let base = b.mesh.verts.len() as u32;
        for p in row.iter() {
            b.v(*p, Vec3::X * s, Vec2::new(p.z, p.y));
        }
        let n = row.len() as u32;
        for i in 0..n {
            let (i0, i1) = (base + i, base + (i + 1) % n);
            if s > 0.0 { b.tri(c, i1, i0) } else { b.tri(c, i0, i1) }
        }
    }
    // the rolled lip of each wheel opening, and the dark of the wheel house behind it
    for s in [-1.0f32, 1.0] {
        for (xc, r, top) in [(XF, AF, 9.0f32), (XR, AR, AR_TOP)] {
            let edge = |k: usize, n: usize| -> (f32, f32) {
                let x = xc - r * (k as f32 / n as f32 * PI).cos();
                (x, (WR + (r * r - (x - xc) * (x - xc)).max(0.0).sqrt()).min(top))
            };
            paint(&mut b);
            let lip: Vec<Vec3> = (0..=24).map(|k| edge(k, 24)).map(|(x, y)| at(x, y, s * (half_w(x) + 0.001))).collect();
            b.tube(&lip, &|_| 0.011, 5, false);
            black(&mut b);
            let (zo, zi) = (half_w(xc) - 0.09, 0.36);
            for flip in [false, true] {
                b.grid(20, 1, flip, |u, v| {
                    let (x, y) = edge((u * 20.0).round() as usize, 20);
                    Vec3::new(x, Y0 + y + 0.004, s * lerp(zo, zi, v))
                }, |u, v| Vec2::new(u, v));
            }
            quad_to(&mut b, [Vec3::new(xc - r - 0.03, Y0 + 0.2, s * zi), Vec3::new(xc + r + 0.03, Y0 + 0.2, s * zi), Vec3::new(xc + r + 0.03, Y0 + r + WR + 0.02, s * zi), Vec3::new(xc - r - 0.03, Y0 + r + WR + 0.02, s * zi)], Vec3::Z * s);
        }
    }
    // the floor pan, seen from below
    black(&mut b);
    quad_to(&mut b, [Vec3::new(-1.95, Y0 + 0.252, -0.66), Vec3::new(1.95, Y0 + 0.252, -0.66), Vec3::new(1.95, Y0 + 0.252, 0.66), Vec3::new(-1.95, Y0 + 0.252, 0.66)], -Vec3::Y);

    // ------------------------------------------------------------------ the glasshouse
    let side = |x: f32, y: f32, s: f32, inset: f32| -> Vec3 { at(x, y, s * (pane_z(y) - inset)) };
    for s in [-1.0f32, 1.0] {
        let out = Vec3::new(0.0, 0.25, s);
        paint(&mut b);
        // pillars: the screen's, the one between the doors, and the broad one at the back
        plate(&mut b, [side(0.63, YB, s, 0.0), side(0.565, YB, s, 0.0), side(0.2, YR, s, 0.0), side(0.268, YR, s, 0.0)], out, 0.035);
        plate(&mut b, [side(-0.205, YB, s, 0.0), side(-0.255, YB, s, 0.0), side(-0.255, YR, s, 0.0), side(-0.205, YR, s, 0.0)], out, 0.03);
        plate(&mut b, [side(-1.09, YB, s, 0.0), side(-1.315, YB, s, 0.0), side(-1.0, YR, s, 0.0), side(-0.86, YR, s, 0.0)], out, 0.035);
        // the rail over the doors
        plate(&mut b, [side(0.268, YR - 0.004, s, 0.0), side(-1.0, YR - 0.004, s, 0.0), side(-1.0, YR + 0.022, s, 0.0), side(0.268, YR + 0.022, s, 0.0)], out, 0.03);
        // the panes, set a little way into their frames
        g.mat(L_WHITE, M_GLASS, rgb(1.0, 1.0, 1.0), 0.0);
        let front = [side(0.565, YB, s, 0.012), side(-0.205, YB, s, 0.012), side(-0.205, YR, s, 0.012), side(0.2, YR, s, 0.012)];
        let rear = [side(-0.255, YB, s, 0.012), side(-1.09, YB, s, 0.012), side(-0.86, YR, s, 0.012), side(-0.255, YR, s, 0.012)];
        quad_to(&mut g, front, out);
        quad_to(&mut g, rear, out);
        // bright frames round them, the bar of the quarter light, the strip along the waist
        chrome(&mut b);
        for pane in [front, rear] {
            let lp: Vec<Vec3> = (0..=4).map(|k| pane[k % 4] + Vec3::new(0.0, 0.0, s * 0.008)).collect();
            b.tube(&lp, &|_| 0.0055, 3, false);
        }
        b.tube(&[side(0.33, YB, s, 0.006), side(0.33, YB + 0.282, s, 0.006)], &|_| 0.007, 3, false);
        b.tube(&[at(-1.33, YB - 0.008, s * (ZB + 0.014)), at(-0.3, YB - 0.008, s * (ZB + 0.014)), at(0.64, YB - 0.008, s * (ZB + 0.014))], &|_| 0.007, 3, false);
        // rain gutter
        b.tube(&[side(0.3, YR + 0.004, s, -0.012) + Vec3::new(0.0, -0.05, 0.0), side(0.25, YR + 0.012, s, -0.014), side(-0.4, YR + 0.014, s, -0.014), side(-0.98, YR + 0.012, s, -0.014), side(-1.06, YR - 0.05, s, -0.012)], &|_| 0.008, 3, false);
    }
    // roof: crowned, rolled down at the edges, drawn in over the two screens
    {
        let prof = [(0.592f32, 1.376f32), (0.596, 1.392), (0.585, 1.404), (0.55, 1.414), (0.42, 1.427), (0.22, 1.434), (0.0, 1.436)];
        let ts = [-0.02f32, 0.0, 0.03, 0.08, 0.2, 0.35, 0.5, 0.65, 0.8, 0.92, 0.97, 1.0, 1.02];
        let rows: Vec<Vec<Vec3>> = ts
            .iter()
            .map(|t| {
                (0..13)
                    .map(|j| {
                        let (z, y) = if j < 7 { prof[j] } else { (-prof[12 - j].0, prof[12 - j].1) };
                        let bow = 1.0 - (z / 0.6) * (z / 0.6);
                        let (xr, xf) = (-1.0 - 0.05 * bow, 0.24 + 0.06 * bow);
                        let tc = t.clamp(0.0, 1.0);
                        // (the last row at each end is the lip that turns down over the screen)
                        let lipd = if *t < 0.0 || *t > 1.0 { 0.02 } else { 0.0 };
                        let end = (1.0 - smoothstep(0.0, 0.14, tc.min(1.0 - tc))).powi(2);
                        Vec3::new(lerp(xr, xf, tc) + (t - tc) * 0.6, Y0 + y - 0.022 * end * (1.0 - (z.abs() / 0.6).powi(3)) - lipd, z)
                    })
                    .collect()
            })
            .collect();
        paint(&mut b);
        skin(&mut b, &rows, &|_, _| true);
        // the lining, seen through the glass
        b.mat(L_CANVAS, M_DEFAULT, rgb(0.62, 0.6, 0.54), 0.9);
        quad_to(&mut b, [Vec3::new(-1.0, Y0 + 1.378, -0.57), Vec3::new(0.27, Y0 + 1.378, -0.57), Vec3::new(0.27, Y0 + 1.378, 0.57), Vec3::new(-1.0, Y0 + 1.378, 0.57)], -Vec3::Y);
    }
    // the two screens, bowed, each in its rubber
    {
        let screen = |u: f32, v: f32| -> Vec3 {
            let k = u * 2.0 - 1.0;
            Vec3::new(lerp(0.62 + 0.085 * (1.0 - k * k), 0.24 + 0.06 * (1.0 - k * k), v), Y0 + lerp(YB, YR + 0.004, v) + 0.012 * (1.0 - k * k) * (v * PI).sin(), lerp(0.665, 0.555, v) * k)
        };
        let back = |u: f32, v: f32| -> Vec3 {
            let k = u * 2.0 - 1.0;
            Vec3::new(lerp(-1.3 - 0.075 * (1.0 - k * k), -0.995 - 0.05 * (1.0 - k * k), v), Y0 + lerp(YB, YR + 0.004, v), lerp(0.655, 0.55, v) * k)
        };
        g.mat(L_WHITE, M_GLASS, rgb(1.0, 1.0, 1.0), 0.0);
        g.grid(12, 5, true, screen, |u, v| Vec2::new(u, v));
        g.grid(12, 5, false, back, |u, v| Vec2::new(u, v));
        for (f, lift) in [(&screen as &dyn Fn(f32, f32) -> Vec3, Vec3::new(0.006, 0.006, 0.0)), (&back as &dyn Fn(f32, f32) -> Vec3, Vec3::new(-0.006, 0.006, 0.0))] {
            let mut lp: Vec<Vec3> = Vec::new();
            lp.extend((0..=12).map(|i| f(i as f32 / 12.0, 0.0)));
            lp.extend((1..=5).map(|i| f(1.0, i as f32 / 5.0)));
            lp.extend((1..=12).map(|i| f(1.0 - i as f32 / 12.0, 1.0)));
            lp.extend((1..=5).map(|i| f(0.0, 1.0 - i as f32 / 5.0)));
            black(&mut b);
            b.tube(&lp, &|_| 0.012, 3, false);
            chrome(&mut b);
            let bright: Vec<Vec3> = lp.iter().map(|p| *p + lift).collect();
            b.tube(&bright, &|_| 0.0045, 3, false);
        }
        // wipers, parked
        black(&mut b);
        for z in [-0.36f32, 0.18] {
            b.cyl(Vec3::new(0.66, Y0 + YB + 0.004, z), Vec3::new(0.655, Y0 + YB + 0.02, z), 0.012, 0.01, 6, false, true);
            b.tube(&[Vec3::new(0.655, Y0 + YB + 0.02, z), screen((z + 0.3 + 0.665) / 1.33, 0.07) + Vec3::new(0.012, 0.01, 0.0), screen((z + 0.42 + 0.665) / 1.33, 0.1) + Vec3::new(0.012, 0.01, 0.0)], &|_| 0.005, 3, false);
        }
    }

    // ------------------------------------------------------------------ inside
    {
        black(&mut b);
        quad_to(&mut b, [Vec3::new(-1.3, Y0 + 0.36, -0.67), Vec3::new(0.6, Y0 + 0.36, -0.67), Vec3::new(0.6, Y0 + 0.36, 0.67), Vec3::new(-1.3, Y0 + 0.36, 0.67)], Vec3::Y);
        b.mat(L_LEATHER, M_DEFAULT, trim, 0.0);
        b.uv_scale = 1.5;
        for s in [-1.0f32, 1.0] {
            // door trims
            quad_to(&mut b, [Vec3::new(BACK, Y0 + 0.36, s * 0.672), Vec3::new(SCUT, Y0 + 0.36, s * 0.672), Vec3::new(SCUT, Y0 + BELT, s * 0.672), Vec3::new(BACK, Y0 + BELT, s * 0.672)], -Vec3::Z * s);
            // front seats
            b.rbox(Vec3::new(-0.02, Y0 + 0.5, s * 0.33), Vec3::new(0.26, 0.07, 0.27), 0.05);
            b.with(translate(-0.3, Y0 + 0.8, s * 0.33) * Mat4::from_rotation_z(0.2), |b| b.rbox(Vec3::ZERO, Vec3::new(0.06, 0.27, 0.27), 0.045));
        }
        // the bench behind, and the shelf under the back window
        b.rbox(Vec3::new(-0.8, Y0 + 0.5, 0.0), Vec3::new(0.25, 0.07, 0.63), 0.05);
        b.with(translate(-1.1, Y0 + 0.77, 0.0) * Mat4::from_rotation_z(0.3), |b| b.rbox(Vec3::ZERO, Vec3::new(0.06, 0.23, 0.63), 0.045));
        quad_to(&mut b, [Vec3::new(-1.42, Y0 + BELT - 0.02, -0.67), Vec3::new(-1.02, Y0 + BELT - 0.02, -0.67), Vec3::new(-1.02, Y0 + BELT - 0.02, 0.67), Vec3::new(-1.42, Y0 + BELT - 0.02, 0.67)], Vec3::Y);
        // the dash: painted steel, a padded top, the clock of the speedometer, the wheel on its column
        paint(&mut b);
        b.rbox(Vec3::new(0.5, Y0 + 0.8, 0.0), Vec3::new(0.1, 0.105, 0.665), 0.03);
        black(&mut b);
        b.rbox(Vec3::new(0.56, Y0 + 0.915, 0.0), Vec3::new(0.17, 0.012, 0.665), 0.01);
        chrome(&mut b);
        b.rbox(Vec3::new(0.397, Y0 + 0.82, -0.36), Vec3::new(0.005, 0.042, 0.12), 0.004);
        b.rbox(Vec3::new(0.397, Y0 + 0.8, 0.2), Vec3::new(0.005, 0.03, 0.09), 0.004);
        let (wc, ax) = (Vec3::new(0.2, Y0 + 0.97, -0.36), Vec3::new(-0.86, 0.5, 0.0).normalize());
        let e2 = ax.cross(Vec3::Z);
        b.mat(L_WHITE, M_DEFAULT, rgb(0.75, 0.7, 0.58), 0.35);
        let ring: Vec<Vec3> = (0..=24).map(|k| (k as f32 / 24.0 * TAU).sin_cos()).map(|(sn, cs)| wc + (Vec3::Z * cs + e2 * sn) * 0.195).collect();
        b.tube(&ring, &|_| 0.011, 4, false);
        for a in [0.0f32, PI] {
            b.cyl(wc - ax * 0.04, wc + (Vec3::Z * a.cos() + e2 * a.sin()) * 0.19, 0.012, 0.009, 6, false, false);
        }
        black(&mut b);
        b.cyl(wc - ax * 0.04, Vec3::new(0.5, Y0 + 0.8, -0.36), 0.02, 0.02, 8, true, true);
    }

    // ------------------------------------------------------------------ what is bolted and sprung on
    for s in [-1.0f32, 1.0] {
        // shut lines of the doors: the rear door's follows the wheel opening
        black(&mut b);
        for x in [0.6f32, -0.23] {
            let ln: Vec<Vec3> = (0..=10).map(|k| lerp(0.3, crest(x) - 0.012, k as f32 / 10.0)).map(|y| at(x, y, s * (flank_z(x, y) + 0.0005))).collect();
            b.tube(&ln, &|_| 0.0035, 2, false);
        }
        let mut ln: Vec<Vec3> = (0..=4).map(|k| lerp(crest(-1.02) - 0.012, 0.71, k as f32 / 4.0)).map(|y| at(-1.02, y, s * (flank_z(-1.02, y) + 0.0005))).collect();
        ln.extend((1..=8).map(|k| lerp(1.3, 0.02, k as f32 / 8.0)).map(|a: f32| (XR + 0.415 * a.cos(), WR + 0.415 * a.sin())).map(|(x, y)| at(x, y, s * (flank_z(x, y) + 0.0005))));
        b.tube(&ln, &|_| 0.0035, 2, false);
        // bonnet and boot lid
        for (x0, x1, inset) in [(SCUT + 0.02, 1.93f32, 0.13f32), (-1.94, BACK - 0.04, 0.2)] {
            let ln: Vec<Vec3> = (0..=14).map(|k| lerp(x0, x1, k as f32 / 14.0)).map(|x| (x, half_w(x) - inset)).map(|(x, z)| at(x, deck_y(x, z) + 0.0005, s * z)).collect();
            b.tube(&ln, &|_| 0.0035, 2, false);
        }
        chrome(&mut b);
        // the moulding the length of the flank, and the one on the sill between the wheels
        let ml: Vec<Vec3> = (0..=30).map(|k| lerp(-1.9, 1.86, k as f32 / 30.0)).map(|x| at(x, 0.735, s * (flank_z(x, 0.735) + 0.003))).collect();
        b.tube(&ml, &|k| if k == 0 || k == 30 { 0.003 } else { 0.0075 }, 3, false);
        let sl: Vec<Vec3> = (0..=8).map(|k| lerp(XR + AR + 0.05, XF - AF - 0.05, k as f32 / 8.0)).map(|x| at(x, 0.3, s * (flank_z(x, 0.3) + 0.004))).collect();
        b.tube(&sl, &|_| 0.011, 3, false);
        // door handles: a pull and the button under the thumb
        for x in [-0.1f32, -0.9] {
            let z = flank_z(x, 0.86);
            b.rbox(at(x, 0.86, s * (z + 0.016)), Vec3::new(0.058, 0.011, 0.007), 0.006);
            b.cyl(at(x + 0.045, 0.86, s * z), at(x + 0.045, 0.86, s * (z + 0.016)), 0.012, 0.011, 8, false, true);
            b.cyl(at(x - 0.045, 0.86, s * z), at(x - 0.045, 0.86, s * (z + 0.016)), 0.008, 0.008, 6, false, false);
        }
        // mud flap behind the rear wheel
        black(&mut b);
        b.rbox(Vec3::new(XR - AR - 0.015, Y0 + 0.27, s * 0.62), Vec3::new(0.005, 0.1, 0.085), 0.004);
    }
    chrome(&mut b);
    // the strip down the middle of the bonnet, the lock of the boot, the filler cap, the aerial, the mirror
    let strip: Vec<Vec3> = (0..=10).map(|k| lerp(0.7, 1.9, k as f32 / 10.0)).map(|x| at(x, deck_y(x, 0.0) + 0.002, 0.0)).collect();
    b.tube(&strip, &|k| if k == 0 { 0.002 } else { 0.006 }, 3, false);
    b.rbox(at(-1.97, deck_y(-1.97, 0.0) - 0.035, 0.0) + Vec3::new(-0.02, 0.0, 0.0), Vec3::new(0.012, 0.012, 0.07), 0.008);
    b.with(translate(-1.6, Y0 + 0.82, flank_z(-1.6, 0.82)) * Mat4::from_rotation_x(FRAC_PI_2), |b| b.lathe(&[(0.038, 0.0), (0.036, 0.008), (0.02, 0.012), (0.0, 0.013)], 14, false));
    b.cyl(at(1.1, crest(1.1) - 0.005, 0.69), at(1.1, crest(1.1) + 0.02, 0.69), 0.008, 0.006, 6, false, true);
    b.cyl(at(1.1, crest(1.1) + 0.02, 0.69), at(1.02, crest(1.1) + 0.8, 0.7), 0.0028, 0.0022, 4, false, true);
    {
        let z = -(flank_z(0.45, BELT) + 0.02);
        b.cyl(at(0.45, BELT - 0.03, z + 0.03), at(0.46, BELT + 0.05, z - 0.06), 0.006, 0.006, 5, false, false);
        b.with(translate(0.46, Y0 + BELT + 0.07, z - 0.075) * Mat4::from_rotation_z(-FRAC_PI_2), |b| b.lathe(&[(0.055, 0.0), (0.05, 0.02), (0.03, 0.032), (0.0, 0.036)], 16, false));
        b.mat(L_WHITE, M_METAL, rgb(0.95, 0.95, 0.96), 0.03);
        b.with(translate(0.459, Y0 + BELT + 0.07, z - 0.075) * Mat4::from_rotation_z(FRAC_PI_2), |b| b.lathe(&[(0.05, 0.0), (0.0, 0.001)], 16, false));
    }
    // exhaust
    b.mat(L_RUST, M_METAL, rgb(0.3, 0.27, 0.24), 0.6);
    b.cyl(Vec3::new(-1.7, Y0 + 0.235, 0.4), Vec3::new(-2.04, Y0 + 0.235, 0.4), 0.021, 0.021, 10, false, true);

    // bumpers: a blade wrapped round each end, two overriders standing on it, the plate
    for (x, s) in [(nose_x(0.44) + 0.04, 1.0f32), (tail_x(0.44) - 0.04, -1.0)] {
        chrome(&mut b);
        b.with(Mat4::from_scale(Vec3::new(0.55, 1.0, 1.0)), |b| {
            let bar: Vec<Vec3> = [(-0.2f32, 0.8f32), (-0.07, 0.795), (-0.015, 0.74), (0.0, 0.6), (0.006, 0.0), (0.0, -0.6), (-0.015, -0.74), (-0.07, -0.795), (-0.2, -0.8)].iter().map(|p| Vec3::new((x + s * p.0) / 0.55, Y0 + 0.44, p.1)).collect();
            b.tube(&bar, &|k| if k == 0 || k == 8 { 0.03 } else { 0.05 }, 8, true);
        });
        for z in [-0.34f32, 0.34] {
            b.rbox(Vec3::new(x + s * 0.022, Y0 + 0.455, z), Vec3::new(0.022, 0.075, 0.028), 0.02);
            black(&mut b);
            b.rbox(Vec3::new(x + s * 0.045, Y0 + 0.455, z), Vec3::new(0.006, 0.04, 0.014), 0.005);
            chrome(&mut b);
        }
        // irons that carry it
        black(&mut b);
        for z in [-0.45f32, 0.45] {
            b.boxx(Vec3::new(x - s * 0.06, Y0 + 0.44, z), Vec3::new(0.06, 0.02, 0.015));
        }
    }
    {
        // plates: the front one on the bumper, the rear one on the panel under the boot lid, with its lamp
        black(&mut b);
        let xf = nose_x(0.44) + 0.07;
        b.rbox(Vec3::new(xf, Y0 + 0.44, 0.0), Vec3::new(0.004, 0.058, 0.185), 0.004);
        b.decal(decal::PLATE_CAR, Vec3::new(xf + 0.0048, Y0 + 0.44, 0.0), Vec3::new(0.0, 0.0, -0.17), Vec3::new(0.0, 0.05, 0.0), 0.45);
        black(&mut b);
        let xr = tail_x(0.63) - 0.006;
        b.rbox(Vec3::new(xr, Y0 + 0.63, 0.0), Vec3::new(0.004, 0.058, 0.185), 0.004);
        b.decal(decal::PLATE_CAR, Vec3::new(xr - 0.0048, Y0 + 0.63, 0.0), Vec3::new(0.0, 0.0, 0.17), Vec3::new(0.0, 0.05, 0.0), 0.45);
        chrome(&mut b);
        b.rbox(Vec3::new(xr - 0.012, Y0 + 0.705, 0.0), Vec3::new(0.014, 0.012, 0.05), 0.008);
    }

    // ------------------------------------------------------------------ the face
    {
        let (gy, gh) = (0.705f32, 0.088f32);
        let gx = nose_x(gy) + 0.004;
        // (half width of the grille, where the lamps are, how they are made)
        let (gw, lamps): (f32, &[(f32, f32)]) = match variant {
            0 => (0.47, &[(0.585, 0.086)]),
            1 => (0.44, &[]),
            _ => (0.39, &[(0.63, 0.062), (0.475, 0.062)]),
        };
        // the opening, dark, and the bars across it
        black(&mut b);
        b.rbox(Vec3::new(gx - 0.004, Y0 + gy, 0.0), Vec3::new(0.012, gh, gw), 0.01);
        b.mat(L_RADIATOR, M_METAL, rgb(0.25, 0.25, 0.25), 0.6);
        quad_to(&mut b, [Vec3::new(gx + 0.0085, Y0 + gy - gh + 0.01, -gw + 0.01), Vec3::new(gx + 0.0085, Y0 + gy - gh + 0.01, gw - 0.01), Vec3::new(gx + 0.0085, Y0 + gy + gh - 0.01, gw - 0.01), Vec3::new(gx + 0.0085, Y0 + gy + gh - 0.01, -gw + 0.01)], Vec3::X);
        chrome(&mut b);
        let bars = if variant == 1 { 5 } else { 9 };
        for k in 0..bars {
            let y = gy - gh + 0.016 + (2.0 * gh - 0.032) * k as f32 / (bars - 1) as f32;
            let thick = if variant != 1 && k == bars / 2 { 0.0085 } else { 0.0038 };
            b.tube(&[Vec3::new(gx + 0.014, Y0 + y, -gw + 0.008), Vec3::new(gx + 0.02, Y0 + y, 0.0), Vec3::new(gx + 0.014, Y0 + y, gw - 0.008)], &|_| thick, 3, false);
        }
        if variant == 1 {
            for k in 0..7 {
                let z = (k as f32 - 3.0) / 3.0 * (gw - 0.03);
                b.rbox(Vec3::new(gx + 0.017, Y0 + gy, z), Vec3::new(0.006, gh - 0.012, 0.006), 0.003);
            }
        }
        let fr: Vec<Vec3> = [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)].iter().map(|(a, c)| Vec3::new(gx + 0.012, Y0 + gy + c * gh, a * gw)).collect();
        b.tube(&fr, &|_| 0.009, 4, false);
        for s in [-1.0f32, 1.0] {
            for &(z, r) in lamps {
                // a round lamp in its plated rim, standing a little proud of the panel
                let c = Vec3::new(nose_x(0.72) + 0.03, Y0 + 0.72, s * z);
                chrome(&mut b);
                b.with(Mat4::from_translation(c) * Mat4::from_rotation_z(-FRAC_PI_2), |b| b.lathe(&[(r + 0.02, -0.06), (r + 0.021, -0.004), (r + 0.014, 0.008), (r + 0.002, 0.006), (r, -0.002)], 24, false));
                crate::vehicle_mesh::lamp(&mut b, &mut g, c, 1.0, r, 0.045, 0.02, M_METAL, rgb(0.9, 0.9, 0.88), rgb(1.0, 1.0, 1.0));
            }
            if variant == 1 {
                // a square lamp behind flat ribbed glass, in a bright frame
                let c = Vec3::new(nose_x(0.72) + 0.012, Y0 + 0.72, s * 0.585);
                chrome(&mut b);
                b.rbox(c, Vec3::new(0.022, 0.07, 0.115), 0.012);
                b.mat(L_WHITE, M_METAL, rgb(0.92, 0.92, 0.9), 0.1);
                b.rbox(c + Vec3::new(0.016, 0.0, 0.0), Vec3::new(0.008, 0.055, 0.1), 0.006);
                g.mat(L_WHITE, M_GLASS, rgb(1.0, 1.0, 1.0), 0.0);
                g.uv_off = Vec2::new(100.0, 0.0);
                g.rbox(c + Vec3::new(0.026, 0.0, 0.0), Vec3::new(0.005, 0.056, 0.101), 0.004);
                g.uv_off = Vec2::ZERO;
            }
            // side lamp and indicator under the head lamp
            let zi = if variant == 2 { 0.55 } else { 0.585 };
            chrome(&mut b);
            b.rbox(Vec3::new(nose_x(0.575) + 0.004, Y0 + 0.575, s * zi), Vec3::new(0.012, 0.026, 0.075), 0.01);
            b.mat(L_WHITE, M_PAINT, rgb(0.85, 0.42, 0.05), 0.2);
            b.rbox(Vec3::new(nose_x(0.575) + 0.012, Y0 + 0.575, s * (zi + 0.03)), Vec3::new(0.008, 0.019, 0.036), 0.007);
            b.mat(L_WHITE, M_PAINT, rgb(0.85, 0.85, 0.8), 0.15);
            b.rbox(Vec3::new(nose_x(0.575) + 0.012, Y0 + 0.575, s * (zi - 0.036)), Vec3::new(0.008, 0.019, 0.03), 0.007);
        }
        // the maker's badge over the grille
        chrome(&mut b);
        b.rbox(Vec3::new(nose_x(0.835) + 0.004, Y0 + 0.835, 0.0), Vec3::new(0.006, 0.014, 0.09), 0.005);
        b.mat(L_WHITE, M_PAINT, rgb(0.5, 0.04, 0.03), 0.2);
        b.rbox(Vec3::new(nose_x(0.835) + 0.009, Y0 + 0.835, 0.0), Vec3::new(0.003, 0.008, 0.03), 0.002);
    }
    // ------------------------------------------------------------------ the tail
    for s in [-1.0f32, 1.0] {
        // (z of the lamp, half height, half width; where its amber part begins, as a fraction from the top or the inside)
        let (zc, hh, hw, yc) = if variant == 1 { (0.5f32, 0.045f32, 0.15f32, 0.76f32) } else { (0.615, 0.115, 0.04, 0.78) };
        let x = tail_x(yc);
        chrome(&mut b);
        b.rbox(Vec3::new(x - 0.004, Y0 + yc, s * zc), Vec3::new(0.018, hh + 0.012, hw + 0.012), 0.012);
        b.mat(L_WHITE, M_METAL, rgb(0.85, 0.85, 0.83), 0.2);
        b.rbox(Vec3::new(x - 0.016, Y0 + yc, s * zc), Vec3::new(0.008, hh, hw), 0.006);
        g.uv_off = Vec2::new(100.0, 0.0);
        if variant == 1 {
            g.mat(L_WHITE, M_GLASS, rgb(0.7, 0.21, 0.07), 0.0);
            g.rbox(Vec3::new(x - 0.027, Y0 + yc, s * (zc + hw * 0.35)), Vec3::new(0.007, hh, hw * 0.65), 0.005);
            g.mat(L_WHITE, M_GLASS, rgb(0.9, 0.5, 0.06), 0.0);
            g.rbox(Vec3::new(x - 0.027, Y0 + yc, s * (zc - hw * 0.66)), Vec3::new(0.007, hh, hw * 0.33), 0.005);
            // and the little upright lamp on the end of the fin
            chrome(&mut b);
            b.rbox(Vec3::new(tail_x(0.86) - 0.004, Y0 + 0.86, s * 0.655), Vec3::new(0.016, 0.04, 0.022), 0.01);
            g.mat(L_WHITE, M_GLASS, rgb(0.9, 0.5, 0.06), 0.0);
            g.rbox(Vec3::new(tail_x(0.86) - 0.02, Y0 + 0.86, s * 0.655), Vec3::new(0.006, 0.03, 0.014), 0.005);
        } else {
            g.mat(L_WHITE, M_GLASS, rgb(0.7, 0.21, 0.07), 0.0);
            g.rbox(Vec3::new(x - 0.027, Y0 + yc - hh * 0.3, s * zc), Vec3::new(0.008, hh * 0.7, hw), 0.006);
            g.mat(L_WHITE, M_GLASS, rgb(0.9, 0.5, 0.06), 0.0);
            g.rbox(Vec3::new(x - 0.027, Y0 + yc + hh * 0.71, s * zc), Vec3::new(0.008, hh * 0.28, hw), 0.006);
        }
        g.uv_off = Vec2::ZERO;
        // reflector on the panel below
        b.mat(L_WHITE, M_PAINT, rgb(0.6, 0.04, 0.03), 0.12);
        b.with(translate(tail_x(0.58) - 0.002, Y0 + 0.58, s * 0.5) * Mat4::from_rotation_z(FRAC_PI_2), |b| b.lathe(&[(0.03, 0.0), (0.026, 0.006), (0.0, 0.008)], 14, false));
    }
    // the maker's name across the boot lid, as a strip of bright script
    chrome(&mut b);
    b.rbox(Vec3::new(tail_x(0.8) - 0.004, Y0 + 0.8, -0.25), Vec3::new(0.004, 0.011, 0.1), 0.003);

    // wheels: the rims painted cream on the old ones, the colour of the body on the last
    let rim = if variant == 2 { col } else { rgb(0.74, 0.72, 0.62) };
    for s in [-1.0f32, 1.0] {
        for x in [XF, XR] {
            wheel(&mut b, x, s, rim);
        }
    }

    // a rack on the roof of the third, as every family had that went to the country at the weekend
    if variant == 2 {
        b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.2, 0.2, 0.2), 0.6);
        b.uv_scale = 1.0;
        let (x0, x1, y, z) = (-0.86f32, 0.12f32, Y0 + 1.52, 0.5f32);
        for s in [-1.0f32, 1.0] {
            b.tube(&[Vec3::new(x0, y, s * z), Vec3::new(x1, y, s * z)], &|_| 0.009, 3, true);
            b.tube(&[Vec3::new(x0, y + 0.07, s * z), Vec3::new(x1, y + 0.07, s * z)], &|_| 0.007, 3, true);
            for x in [x0 + 0.06, x1 - 0.06] {
                b.tube(&[Vec3::new(x, y + 0.07, s * z), Vec3::new(x, y, s * z), Vec3::new(x, Y0 + 1.4, s * 0.592)], &|_| 0.007, 3, false);
            }
        }
        for k in 0..6 {
            let x = lerp(x0, x1, k as f32 / 5.0);
            b.tube(&[Vec3::new(x, y, -z), Vec3::new(x, y, z)], &|_| 0.007, 3, false);
        }
        for x in [x0, x1] {
            b.tube(&[Vec3::new(x, y + 0.07, -z), Vec3::new(x, y + 0.07, z)], &|_| 0.007, 3, false);
        }
    }

    let (mut body, mut glass) = (b.finish(), g.finish());
    knocks(&mut body, variant);
    knocks(&mut glass, variant);
    (ModelDesc { opaque: body, cutout: Mesh::default() }, glass)
}

/// Twenty years of car parks and gateposts: a few shallow dents, different on each car.
fn knocks(mesh: &mut Mesh, variant: u8) {
    const DENTS: [[([f32; 3], f32, f32, [f32; 3]); 4]; 3] = [
        [([1.75, -0.05, 0.74], 0.3, 0.022, [-0.4, 0.0, -1.0]), ([-0.6, -0.1, -0.78], 0.34, 0.014, [0.0, 0.0, 1.0]), ([-1.9, 0.1, 0.4], 0.3, 0.016, [1.0, 0.0, 0.0]), ([1.3, 0.2, -0.2], 0.4, 0.008, [0.0, -1.0, 0.0])],
        [([-1.75, 0.0, -0.72], 0.32, 0.024, [0.3, 0.0, 1.0]), ([0.2, -0.15, 0.78], 0.3, 0.012, [0.0, 0.0, -1.0]), ([1.95, 0.05, -0.45], 0.26, 0.018, [-1.0, 0.0, 0.0]), ([-1.6, 0.2, 0.1], 0.36, 0.008, [0.0, -1.0, 0.0])],
        [([0.9, 0.05, 0.76], 0.28, 0.016, [0.0, 0.0, -1.0]), ([-1.5, -0.05, 0.75], 0.3, 0.02, [0.2, 0.0, -1.0]), ([1.9, 0.0, 0.5], 0.3, 0.02, [-1.0, 0.0, 0.0]), ([-0.4, 0.72, -0.2], 0.4, 0.01, [0.0, -1.0, 0.0])],
    ];
    for v in &mut mesh.verts {
        // (lettering stays where it was put, and wheels stay round)
        if v.params[0] == L_DECALS || v.params[1] == M_RUBBER {
            continue;
        }
        let p = Vec3::from(v.pos);
        let mut q = p;
        for (c, r, depth, dir) in DENTS[variant as usize % 3] {
            let t = (p - Vec3::from(c)).length() / r;
            if t < 1.0 {
                q += Vec3::from(dir).normalize() * depth * (1.0 - t * t) * (1.0 - t * t);
            }
        }
        v.pos = q.into();
    }
}

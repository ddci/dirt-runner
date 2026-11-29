//! What lives in the forest: squirrels on the trunks, hares in the undergrowth, small birds between the
//! crowns, a hawk overhead, butterflies over the meadows. They exist only around the camera: whoever is
//! left far behind turns up again somewhere ahead.
use crate::mesh::*;
use crate::render::{Instance, ModelDesc, Renderer};
use crate::scene::Dyn;
use crate::terrain::Terrain;
use crate::texgen::*;
use crate::util::*;
use crate::world::{Species, World, HALF};
use glam::{Mat4, Vec2, Vec3};

pub struct WildModels {
    squirrel: usize,
    squirrel_tail: usize,
    hare: usize,
    bird: usize,
    wing: usize,
    butterfly: usize,
}

fn op(b: MeshBuilder) -> ModelDesc {
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}

/// Paint the underside of what was built since `first` with a second colour.
fn belly(b: &mut MeshBuilder, first: usize, top: Vec3, under: Vec3, split: f32) {
    for v in &mut b.mesh.verts[first..] {
        let k = smoothstep(split - 0.25, split + 0.25, -v.nrm[1]);
        let c = top.lerp(under, k);
        v.color = [(c.x * 255.0) as u8, (c.y * 255.0) as u8, (c.z * 255.0) as u8, 255];
    }
}

/// Red squirrel, +X forward, feet on y = 0.
fn squirrel() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_CANVAS, M_DEFAULT, rgb(1.0, 1.0, 1.0), 0.9);
    b.uv_scale = 9.0;
    let first = b.mesh.verts.len();
    b.loft(
        &[
            (Vec3::new(-0.105, 0.046, 0.0), 0.0005, 0.0005),
            (Vec3::new(-0.095, 0.046, 0.0), 0.03, 0.035),
            (Vec3::new(-0.05, 0.052, 0.0), 0.041, 0.047),
            (Vec3::new(0.0, 0.048, 0.0), 0.034, 0.04),
            (Vec3::new(0.05, 0.05, 0.0), 0.03, 0.036),
            (Vec3::new(0.085, 0.063, 0.0), 0.022, 0.026),
            (Vec3::new(0.112, 0.072, 0.0), 0.024, 0.026),
            (Vec3::new(0.137, 0.067, 0.0), 0.016, 0.018),
            (Vec3::new(0.152, 0.062, 0.0), 0.007, 0.008),
            (Vec3::new(0.156, 0.061, 0.0), 0.0005, 0.0005),
        ],
        Vec3::Z,
        18,
        40,
    );
    // haunches and forelegs, folded under the body
    for s in [-1.0f32, 1.0] {
        b.loft(&[(Vec3::new(-0.07, 0.07, s * 0.03), 0.004, 0.004), (Vec3::new(-0.062, 0.05, s * 0.036), 0.024, 0.03), (Vec3::new(-0.045, 0.022, s * 0.04), 0.016, 0.022), (Vec3::new(-0.02, 0.008, s * 0.04), 0.009, 0.008), (Vec3::new(0.012, 0.005, s * 0.04), 0.007, 0.005), (Vec3::new(0.02, 0.004, s * 0.04), 0.001, 0.001)], Vec3::Z, 10, 12);
        b.loft(&[(Vec3::new(0.05, 0.055, s * 0.022), 0.004, 0.004), (Vec3::new(0.055, 0.035, s * 0.026), 0.011, 0.013), (Vec3::new(0.064, 0.012, s * 0.026), 0.007, 0.007), (Vec3::new(0.08, 0.004, s * 0.026), 0.006, 0.004), (Vec3::new(0.086, 0.003, s * 0.026), 0.001, 0.001)], Vec3::Z, 8, 10);
        // tufted ears
        b.loft(&[(Vec3::new(0.104, 0.09, s * 0.016), 0.009, 0.005), (Vec3::new(0.1, 0.108, s * 0.02), 0.007, 0.004), (Vec3::new(0.096, 0.13, s * 0.023), 0.001, 0.001)], Vec3::Z, 8, 6);
    }
    belly(&mut b, first, Vec3::new(0.5, 0.21, 0.07), Vec3::new(0.85, 0.8, 0.72), 0.55);
    b.mat(L_WHITE, M_DEFAULT, rgb(0.01, 0.01, 0.01), 0.25);
    for s in [-1.0f32, 1.0] {
        b.ellipsoid(Vec3::new(0.124, 0.079, s * 0.02), Vec3::new(0.005, 0.006, 0.004), 8, 6, |_| 0.0);
    }
    b.ellipsoid(Vec3::new(0.155, 0.062, 0.0), Vec3::splat(0.004), 6, 5, |_| 0.0);
    op(b)
}

/// The brush, hinged at its root (origin): up, back and over.
fn squirrel_tail() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_CANVAS, M_DEFAULT, rgb(0.52, 0.22, 0.07), 0.95);
    b.uv_scale = 9.0;
    b.loft(
        &[
            (Vec3::new(0.0, 0.0, 0.0), 0.006, 0.006),
            (Vec3::new(-0.03, 0.02, 0.0), 0.02, 0.02),
            (Vec3::new(-0.06, 0.07, 0.0), 0.034, 0.03),
            (Vec3::new(-0.065, 0.13, 0.0), 0.04, 0.034),
            (Vec3::new(-0.04, 0.185, 0.0), 0.036, 0.032),
            (Vec3::new(0.0, 0.21, 0.0), 0.026, 0.024),
            (Vec3::new(0.03, 0.205, 0.0), 0.012, 0.012),
            (Vec3::new(0.04, 0.2, 0.0), 0.0005, 0.0005),
        ],
        Vec3::Z,
        14,
        28,
    );
    op(b)
}

/// Mountain hare in its summer coat, +X forward, feet on y = 0.
fn hare() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_CANVAS, M_DEFAULT, rgb(1.0, 1.0, 1.0), 0.9);
    b.uv_scale = 7.0;
    let first = b.mesh.verts.len();
    b.loft(
        &[
            (Vec3::new(-0.25, 0.15, 0.0), 0.0005, 0.0005),
            (Vec3::new(-0.235, 0.15, 0.0), 0.06, 0.07),
            (Vec3::new(-0.15, 0.16, 0.0), 0.085, 0.105),
            (Vec3::new(-0.02, 0.15, 0.0), 0.078, 0.092),
            (Vec3::new(0.1, 0.15, 0.0), 0.066, 0.08),
            (Vec3::new(0.17, 0.19, 0.0), 0.046, 0.056),
            (Vec3::new(0.215, 0.235, 0.0), 0.046, 0.05),
            (Vec3::new(0.26, 0.225, 0.0), 0.034, 0.038),
            (Vec3::new(0.295, 0.21, 0.0), 0.018, 0.02),
            (Vec3::new(0.305, 0.207, 0.0), 0.0005, 0.0005),
        ],
        Vec3::Z,
        20,
        44,
    );
    for s in [-1.0f32, 1.0] {
        // the long hind leg, folded: thigh, shank along the ground, foot
        b.loft(&[(Vec3::new(-0.17, 0.2, s * 0.06), 0.008, 0.008), (Vec3::new(-0.15, 0.14, s * 0.075), 0.05, 0.065), (Vec3::new(-0.1, 0.06, s * 0.08), 0.03, 0.04), (Vec3::new(-0.14, 0.022, s * 0.08), 0.018, 0.018), (Vec3::new(-0.04, 0.012, s * 0.08), 0.016, 0.012), (Vec3::new(0.01, 0.008, s * 0.08), 0.002, 0.002)], Vec3::Z, 12, 16);
        b.loft(&[(Vec3::new(0.1, 0.16, s * 0.045), 0.008, 0.008), (Vec3::new(0.11, 0.1, s * 0.05), 0.022, 0.026), (Vec3::new(0.12, 0.03, s * 0.05), 0.013, 0.014), (Vec3::new(0.15, 0.008, s * 0.05), 0.012, 0.008), (Vec3::new(0.165, 0.006, s * 0.05), 0.002, 0.002)], Vec3::Z, 10, 12);
        // ears, laid back a little
        b.loft(&[(Vec3::new(0.2, 0.27, s * 0.025), 0.012, 0.008), (Vec3::new(0.175, 0.33, s * 0.034), 0.018, 0.007), (Vec3::new(0.15, 0.39, s * 0.04), 0.012, 0.005), (Vec3::new(0.14, 0.41, s * 0.042), 0.001, 0.001)], Vec3::Z, 10, 10);
    }
    belly(&mut b, first, Vec3::new(0.2, 0.145, 0.09), Vec3::new(0.5, 0.45, 0.38), 0.6);
    // scut
    b.mat(L_CANVAS, M_DEFAULT, rgb(0.8, 0.78, 0.72), 0.95);
    b.ellipsoid(Vec3::new(-0.25, 0.17, 0.0), Vec3::new(0.03, 0.03, 0.03), 10, 8, |_| 0.0);
    b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.012, 0.01), 0.25);
    for s in [-1.0f32, 1.0] {
        b.ellipsoid(Vec3::new(0.245, 0.243, s * 0.036), Vec3::new(0.008, 0.009, 0.006), 8, 6, |_| 0.0);
    }
    op(b)
}

/// A great tit: black cap, white cheek, yellow breast. +X forward, origin at the body's middle.
fn bird() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_CANVAS, M_DEFAULT, rgb(1.0, 1.0, 1.0), 0.85);
    b.uv_scale = 12.0;
    let first = b.mesh.verts.len();
    b.loft(
        &[
            (Vec3::new(-0.055, 0.004, 0.0), 0.0005, 0.0005),
            (Vec3::new(-0.045, 0.004, 0.0), 0.014, 0.014),
            (Vec3::new(-0.01, 0.0, 0.0), 0.024, 0.025),
            (Vec3::new(0.025, 0.006, 0.0), 0.021, 0.022),
            (Vec3::new(0.048, 0.018, 0.0), 0.017, 0.018),
            (Vec3::new(0.064, 0.02, 0.0), 0.011, 0.011),
            (Vec3::new(0.071, 0.019, 0.0), 0.0005, 0.0005),
        ],
        Vec3::Z,
        14,
        28,
    );
    for v in &mut b.mesh.verts[first..] {
        let p = Vec3::from(v.pos);
        let under = smoothstep(-0.1, 0.5, -v.nrm[1]);
        let mut c = Vec3::new(0.3, 0.36, 0.2).lerp(Vec3::new(0.85, 0.75, 0.16), under);
        let head = smoothstep(0.03, 0.042, p.x);
        let cheek = head * smoothstep(0.004, 0.012, p.z.abs()) * smoothstep(0.03, 0.02, p.y) * smoothstep(0.004, 0.012, p.y);
        c = c.lerp(Vec3::new(0.02, 0.02, 0.025), head).lerp(Vec3::new(0.9, 0.9, 0.88), cheek);
        v.color = [(c.x * 255.0) as u8, (c.y * 255.0) as u8, (c.z * 255.0) as u8, 255];
    }
    // tail and beak
    b.mat(L_CANVAS, M_DEFAULT, rgb(0.16, 0.18, 0.2), 0.8);
    b.loft(&[(Vec3::new(-0.04, 0.004, 0.0), 0.008, 0.004), (Vec3::new(-0.08, 0.008, 0.0), 0.011, 0.002), (Vec3::new(-0.115, 0.012, 0.0), 0.012, 0.0015), (Vec3::new(-0.12, 0.012, 0.0), 0.001, 0.001)], Vec3::Z, 8, 8);
    b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.4);
    b.loft(&[(Vec3::new(0.066, 0.02, 0.0), 0.004, 0.004), (Vec3::new(0.08, 0.018, 0.0), 0.0005, 0.0005)], Vec3::Z, 6, 3);
    op(b)
}

/// One wing, hinged at the shoulder (origin), reaching out along +Z.
fn wing() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_CANVAS, M_DEFAULT, rgb(0.2, 0.24, 0.28), 0.8);
    b.uv_scale = 12.0;
    b.loft(&[(Vec3::new(0.0, 0.0, 0.0), 0.02, 0.003), (Vec3::new(-0.005, 0.0, 0.04), 0.03, 0.0025), (Vec3::new(-0.015, 0.0, 0.08), 0.024, 0.002), (Vec3::new(-0.03, 0.0, 0.11), 0.01, 0.001), (Vec3::new(-0.034, 0.0, 0.115), 0.001, 0.0005)], Vec3::X, 8, 10);
    op(b)
}

/// Both wings of a butterfly in one piece; the game folds it along the body by drawing it twice.
fn butterfly() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_WHITE, M_DEFAULT, rgb(1.0, 1.0, 1.0), 0.8);
    // one wing along +Z, both faces
    let pts = [Vec3::new(0.012, 0.0, 0.0), Vec3::new(0.02, 0.0, 0.03), Vec3::new(0.002, 0.0, 0.034), Vec3::new(-0.016, 0.0, 0.024), Vec3::new(-0.014, 0.0, 0.0)];
    for (n, order) in [(Vec3::Y, [0usize, 1, 2, 3, 4]), (Vec3::NEG_Y, [4, 3, 2, 1, 0])] {
        let base = b.mesh.verts.len() as u32;
        for (k, i) in order.iter().enumerate() {
            // dark tips
            b.col = if pts[*i].z > 0.028 { rgb(0.25, 0.22, 0.2) } else { rgb(1.0, 1.0, 1.0) };
            b.v(pts[*i], n, Vec2::new(k as f32 * 0.2, 0.0));
        }
        for k in 1..4u32 {
            b.tri(base, base + k, base + k + 1);
        }
    }
    op(b)
}

/// Mushrooms: 0 a fly agaric with a young one beside it, 1 a pair of ceps, 2 a troop of small brown caps.
pub fn mushroom(v: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(600 + v as u64);
    let mut one = |b: &mut MeshBuilder, at: Vec3, h: f32, cap_r: f32, dome: f32, cap: [u8; 4], stem: [u8; 4], dots: bool, rng: &mut Rng| {
        let lean = Vec3::new(rng.sf() * 0.12, 1.0, rng.sf() * 0.12).normalize();
        b.with(Mat4::from_translation(at) * Mat4::from_quat(glam::Quat::from_rotation_arc(Vec3::Y, lean)), |b| {
            b.mat(L_WHITE, M_DEFAULT, stem, 0.75);
            let sr = cap_r * 0.2 + 0.006;
            b.lathe(&[(sr * 1.5, -0.02), (sr * 1.25, h * 0.12), (sr, h * 0.5), (sr * 0.9, h * 0.92)], 20, false);
            // gills underneath, then the cap
            b.mat(L_WHITE, M_DEFAULT, rgb(0.82, 0.78, 0.66), 0.8);
            b.lathe(&[(sr * 0.9, h * 0.9), (cap_r * 0.97, h * 0.93)], 24, false);
            b.mat(L_WHITE, M_DEFAULT, cap, 0.35);
            let prof: Vec<(f32, f32)> = (0..=9).map(|i| {
                let a = i as f32 / 9.0 * std::f32::consts::FRAC_PI_2;
                (cap_r * a.cos().powf(0.8), h * 0.93 + cap_r * dome * a.sin())
            }).collect();
            b.lathe(&prof, 24, false);
            if dots {
                b.mat(L_WHITE, M_DEFAULT, rgb(0.92, 0.9, 0.84), 0.8);
                for _ in 0..16 {
                    let (a, e) = (rng.range(0.0, 6.283), rng.range(0.15, 1.35));
                    let d = Vec3::new(a.cos() * e.cos().powf(0.8), dome * e.sin(), a.sin() * e.cos().powf(0.8));
                    let r = cap_r * rng.range(0.05, 0.1);
                    b.ellipsoid(Vec3::new(0.0, h * 0.93, 0.0) + d * cap_r, Vec3::new(r, r * 0.45, r), 8, 5, |_| 0.0);
                }
            }
        });
    };
    match v {
        0 => {
            one(&mut b, Vec3::ZERO, 0.14, 0.075, 0.5, rgb(0.62, 0.05, 0.03), rgb(0.88, 0.86, 0.8), true, &mut rng);
            one(&mut b, Vec3::new(0.11, 0.0, 0.05), 0.07, 0.035, 0.95, rgb(0.66, 0.06, 0.03), rgb(0.88, 0.86, 0.8), true, &mut rng);
        }
        1 => {
            one(&mut b, Vec3::ZERO, 0.1, 0.07, 0.6, rgb(0.3, 0.17, 0.08), rgb(0.72, 0.64, 0.5), false, &mut rng);
            one(&mut b, Vec3::new(-0.09, 0.0, 0.07), 0.07, 0.045, 0.7, rgb(0.34, 0.2, 0.1), rgb(0.72, 0.64, 0.5), false, &mut rng);
        }
        _ => {
            for _ in 0..7 {
                let p = Vec3::new(rng.sf() * 0.16, 0.0, rng.sf() * 0.16);
                one(&mut b, p, rng.range(0.04, 0.08), rng.range(0.018, 0.03), 0.8, rgb(0.5, 0.36, 0.18), rgb(0.7, 0.62, 0.48), false, &mut rng);
            }
        }
    }
    op(b)
}

/// An anthill: a heap of needles and twigs against the foot of a tree. No two sides alike: the outline
/// wanders, one flank has slumped into an apron, the top sits off centre, the surface is lumpy with
/// twigs lying on it, and grass grows into its foot.
pub fn anthill() -> ModelDesc {
    let mut b = MeshBuilder::new();
    let mut rng = Rng::new(7741);
    b.mat(L_FOREST, M_DEFAULT, rgb(0.5, 0.43, 0.33), 0.95);
    b.uv_scale = 1.0;
    let tau = std::f32::consts::TAU;
    // how far the heap reaches in each direction, and how high it stands at a point
    let reach = |a: f32| 0.6 * (1.0 + 0.2 * (a + 0.7).sin() + 0.13 * (2.0 * a + 2.1).sin() + 0.07 * (3.0 * a + 0.4).sin() + 0.04 * (5.0 * a + 1.9).sin());
    let height = move |x: f32, z: f32| -> f32 {
        // the top is off centre, away from the slumped side
        let (cx, cz) = (x + 0.07, z - 0.05);
        let a = cz.atan2(cx);
        let t = (cx * cx + cz * cz).sqrt() / reach(a);
        let p = Vec3::new(x, 0.0, z);
        let lump = fbm3(p * 4.5, 3, 77) * 0.07 + fbm3(p * 17.0, 2, 78) * 0.022;
        if t >= 1.0 {
            // the foot runs out into the ground, then under it
            return -0.14 * smoothstep(1.0, 1.3, t) + lump * (1.0 - smoothstep(1.0, 1.2, t));
        }
        // steeper on one flank, a long apron on the other
        let slump = 0.5 + 0.5 * (a - 2.2).cos();
        let prof = (1.0 - t.powf(lerp(1.9, 1.15, slump))).powf(lerp(0.85, 1.35, slump));
        0.62 * (1.0 - 0.22 * slump) * prof + lump * (0.35 + 0.65 * prof.min(1.0))
    };
    let first = b.mesh.verts.len();
    b.grid(44, 44, true, |u, v| {
        let (x, z) = ((u - 0.5) * 1.9, (v - 0.5) * 1.9);
        Vec3::new(x, height(x, z), z)
    }, |u, v| Vec2::new(u * 2.6, v * 2.6));
    for v in &mut b.mesh.verts[first..] {
        // paler and drier on top, dark and damp in the hollows and at the foot
        let p = Vec3::from(v.pos);
        let k = (0.62 + 0.5 * saturate(p.y / 0.5) + fbm3(p * 9.0, 2, 79) * 0.5).clamp(0.5, 1.25);
        for c in 0..3 {
            v.color[c] = (v.color[c] as f32 * k).min(255.0) as u8;
        }
    }
    // twigs and bits of bark lying on the heap, each its own way
    for i in 0..70 {
        let (x, z) = (rng.sf() * 0.62, rng.sf() * 0.62);
        let y = height(x, z);
        if y < 0.02 {
            continue;
        }
        let e = 0.03;
        let n = Vec3::new(height(x - e, z) - height(x + e, z), 2.0 * e, height(x, z - e) - height(x, z + e)).normalize();
        let a = rng.range(0.0, tau);
        let dir = (Vec3::new(a.cos(), 0.0, a.sin()) - n * n.dot(Vec3::new(a.cos(), 0.0, a.sin()))).normalize_or_zero();
        let (len, rad) = (rng.range(0.07, 0.22), rng.range(0.004, 0.011));
        let c = Vec3::new(x, y, z) + n * rad * 0.6;
        let g = rng.range(0.55, 1.0);
        b.mat(if i % 3 == 0 { L_BARK_BIRCH } else { L_BARK_PINE }, M_DEFAULT, rgb(0.5 * g, 0.4 * g, 0.3 * g), 0.9);
        b.cyl(c - dir * len * 0.5 + n * rng.range(-0.004, 0.012), c + dir * len * 0.5 + n * rng.range(-0.004, 0.02), rad, rad * 0.6, 4, true, true);
    }
    // grass and a fern frond or two growing into the foot
    let mut cut = MeshBuilder::new();
    for i in 0..22 {
        let a = i as f32 / 22.0 * tau + rng.sf() * 0.2;
        let d = reach(a) * rng.range(0.82, 1.08);
        let (x, z) = (a.cos() * d - 0.07, a.sin() * d + 0.05);
        let y = height(x, z).max(-0.03) - 0.02;
        let (w, h) = (rng.range(0.16, 0.3), rng.range(0.16, 0.38));
        let g = rng.range(0.7, 1.05);
        // (dull, and darker than the meadow: this grass stands in the shade of the forest)
        cut.mat(L_GRASS_CARD, M_FOLIAGE, [(0.4 * g * 255.0) as u8, (0.47 * g * 255.0) as u8, (0.33 * g * 255.0) as u8, 150], 0.8);
        let fern = i % 5 == 2;
        let (uv0, uv1) = if fern { (Vec2::new(0.004, 0.504), Vec2::new(0.496, 0.996)) } else { (Vec2::new(0.004, 0.004), Vec2::new(0.496, 0.496)) };
        let yaw = rng.range(0.0, tau);
        for k in 0..2 {
            let t = yaw + k as f32 * 1.571;
            let side = Vec3::new(t.cos(), 0.0, t.sin()) * w * if fern { 1.4 } else { 1.0 };
            let lean = Vec3::new(a.cos(), 0.0, a.sin()) * h * 0.25;
            let o = Vec3::new(x, y, z);
            cut.card(o - side, o + side, o + side + Vec3::Y * h + lean, o - side + Vec3::Y * h + lean, Vec3::new(a.cos() * 0.3, 0.95, a.sin() * 0.3).normalize(), uv0, uv1);
        }
    }
    ModelDesc { opaque: b.finish(), cutout: cut.finish() }
}

impl WildModels {
    /// For looking the models over in a row.
    pub fn all(&self) -> [usize; 6] {
        [self.squirrel, self.squirrel_tail, self.hare, self.bird, self.wing, self.butterfly]
    }
    pub fn build(r: &mut Renderer) -> WildModels {
        WildModels { squirrel: r.add_model(&squirrel()), squirrel_tail: r.add_model(&squirrel_tail()), hare: r.add_model(&hare()), bird: r.add_model(&bird()), wing: r.add_model(&wing()), butterfly: r.add_model(&butterfly()) }
    }
}

// ------------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Tree {
    pos: Vec3,
    r: f32,
    height: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Sq {
    Forage,
    Run,
    Up,
    Perch,
    Down,
}

struct Squirrel {
    tree: usize,
    st: Sq,
    /// on the ground
    pos: Vec2,
    target: Vec2,
    yaw: f32,
    /// on the trunk: angle round it, height, height it is making for
    ang: f32,
    h: f32,
    goal_h: f32,
    wait: f32,
    phase: f32,
    scared: bool,
}

struct Hare {
    pos: Vec2,
    yaw: f32,
    bolt: f32,
    wait: f32,
    phase: f32,
    speed: f32,
}

struct Bird {
    from: Vec3,
    to: Vec3,
    /// 0..1 along the flight, >= 1 perched
    t: f32,
    dur: f32,
    wait: f32,
    phase: f32,
    yaw: f32,
}

struct Butterfly {
    home: Vec3,
    phase: f32,
    kind: u8,
}

pub struct Wildlife {
    trees: Vec<Tree>,
    grid: Vec<Vec<u32>>,
    squirrels: Vec<Squirrel>,
    hares: Vec<Hare>,
    birds: Vec<Bird>,
    flies: Vec<Butterfly>,
    hawk: f32,
    rng: Rng,
    time: f32,
    day: f32,
}

const CELL: f32 = 20.0;
const GN: usize = 20;

impl Wildlife {
    pub fn new(world: &World) -> Wildlife {
        let mut trees = Vec::new();
        let mut grid = vec![Vec::new(); GN * GN];
        for t in &world.trees {
            let (r, h) = match t.species {
                Species::Spruce | Species::Larch => (0.2, 19.0),
                Species::Pine | Species::Cedar => (0.22, 20.0),
                Species::Birch | Species::Aspen => (0.14, 15.0),
                _ => continue,
            };
            let (cx, cz) = (((t.pos.x + HALF) / CELL) as usize, ((t.pos.z + HALF) / CELL) as usize);
            if cx < GN && cz < GN {
                grid[cz * GN + cx].push(trees.len() as u32);
                trees.push(Tree { pos: t.pos, r: r * t.scale, height: h * t.scale });
            }
        }
        Wildlife { trees, grid, squirrels: Vec::new(), hares: Vec::new(), birds: Vec::new(), flies: Vec::new(), hawk: 0.0, rng: Rng::new(90210), time: 0.0, day: 1.0 }
    }

    /// A tree somewhere between `rmin` and `rmax` of `p`.
    fn tree_near(&mut self, p: Vec3, rmin: f32, rmax: f32) -> Option<usize> {
        for _ in 0..12 {
            let a = self.rng.range(0.0, 6.283);
            let d = self.rng.range(rmin, rmax);
            let (x, z) = (p.x + a.cos() * d, p.z + a.sin() * d);
            let (cx, cz) = (((x + HALF) / CELL) as isize, ((z + HALF) / CELL) as isize);
            if cx < 0 || cz < 0 || cx >= GN as isize || cz >= GN as isize {
                continue;
            }
            let cell = &self.grid[cz as usize * GN + cx as usize];
            if cell.is_empty() {
                continue;
            }
            let i = cell[self.rng.int(cell.len() as u32) as usize] as usize;
            let dd = Vec2::new(self.trees[i].pos.x - p.x, self.trees[i].pos.z - p.z).length();
            if dd >= rmin * 0.7 && dd <= rmax * 1.2 {
                return Some(i);
            }
        }
        None
    }

    fn perch_on(&mut self, tree: usize) -> Vec3 {
        let t = self.trees[tree];
        let a = self.rng.range(0.0, 6.283);
        let f = self.rng.range(0.45, 0.9);
        let out = (1.0 - f) * 2.2 + 0.3;
        t.pos + Vec3::new(a.cos() * out, t.height * f, a.sin() * out)
    }

    pub fn update(&mut self, dt: f32, veh_pos: Vec3, veh_speed: f32, world: &World, cam: Vec3, night: f32, rain: f32) {
        self.time += dt;
        self.day = (1.0 - night) * (1.0 - rain * 0.8);
        let loud = veh_speed > 1.5;
        // ---------------- squirrels
        while self.squirrels.len() < 26 {
            let Some(tree) = self.tree_near(cam, 12.0, 70.0) else { break };
            let t = self.trees[tree];
            let a = self.rng.range(0.0, 6.283);
            let up = self.rng.chance(0.45);
            let pos = Vec2::new(t.pos.x + a.cos() * 1.2, t.pos.z + a.sin() * 1.2);
            self.squirrels.push(Squirrel { tree, st: if up { Sq::Perch } else { Sq::Forage }, pos, target: pos, yaw: a, ang: a, h: if up { self.rng.range(2.5, 7.0) } else { 0.0 }, goal_h: 0.0, wait: self.rng.range(1.0, 6.0), phase: self.rng.range(0.0, 6.0), scared: false });
        }
        let mut i = 0;
        while i < self.squirrels.len() {
            let tr = self.trees[self.squirrels[i].tree];
            if Vec2::new(tr.pos.x - cam.x, tr.pos.z - cam.z).length() > 95.0 {
                self.squirrels.swap_remove(i);
                continue;
            }
            let near = Vec2::new(self.squirrels[i].pos.x - veh_pos.x, self.squirrels[i].pos.y - veh_pos.z).length();
            let danger = near < 13.0 && loud;
            let (r1, r2, r3, r4) = (self.rng.f(), self.rng.f(), self.rng.f(), self.rng.f());
            let hop_to = if r3 < 0.22 { self.tree_near(tr.pos, 3.0, 13.0) } else { None };
            let s = &mut self.squirrels[i];
            s.phase += dt * if s.st == Sq::Run { 22.0 } else { 6.0 };
            s.wait -= dt;
            let foot = Vec2::new(tr.pos.x, tr.pos.z);
            match s.st {
                Sq::Forage => {
                    if danger {
                        s.scared = true;
                        s.target = foot;
                        s.st = Sq::Run;
                    } else if s.wait <= 0.0 {
                        s.scared = false;
                        if let Some(nt) = hop_to {
                            // off to another tree
                            s.tree = nt;
                            let np = self.trees[nt].pos;
                            s.target = Vec2::new(np.x, np.z);
                            s.st = Sq::Run;
                            s.goal_h = 0.0;
                        } else if r1 < 0.3 {
                            s.target = foot;
                            s.st = Sq::Run;
                        } else {
                            let a = r2 * 6.283;
                            s.target = foot + Vec2::new(a.cos(), a.sin()) * (0.8 + 2.4 * r4);
                            s.st = Sq::Run;
                            s.goal_h = -1.0;
                        }
                    }
                }
                Sq::Run => {
                    let tr = self.trees[s.tree];
                    let foot = Vec2::new(tr.pos.x, tr.pos.z);
                    let to_trunk = s.goal_h >= 0.0 || s.scared;
                    let goal = if to_trunk { foot } else { s.target };
                    let d = goal - s.pos;
                    let len = d.length();
                    let stop = if to_trunk { tr.r + 0.1 } else { 0.08 };
                    if len <= stop {
                        if to_trunk {
                            s.ang = (s.pos.y - foot.y).atan2(s.pos.x - foot.x);
                            s.h = 0.05;
                            s.goal_h = if s.scared { 6.0 + 4.0 * r1 } else { 2.0 + 6.0 * r1 }.min(tr.height * 0.6);
                            s.st = Sq::Up;
                        } else {
                            s.st = Sq::Forage;
                            s.wait = 1.0 + 4.0 * r2;
                            s.goal_h = 0.0;
                        }
                    } else {
                        let v = if s.scared { 5.0 } else { 2.8 };
                        s.pos += d / len * (v * dt).min(len);
                        s.yaw = (-d.y).atan2(d.x);
                    }
                }
                Sq::Up => {
                    s.h += dt * if s.scared { 3.4 } else { 1.7 };
                    s.ang += dt * 0.9;
                    if s.h >= s.goal_h {
                        s.st = Sq::Perch;
                        s.wait = 4.0 + 9.0 * r1;
                    }
                }
                Sq::Perch => {
                    if s.wait <= 0.0 && !danger {
                        s.scared = false;
                        s.st = Sq::Down;
                    }
                }
                Sq::Down => {
                    if danger {
                        s.scared = true;
                        s.goal_h = (s.h + 4.0).min(tr.height * 0.6);
                        s.st = Sq::Up;
                    } else {
                        s.h -= dt * 1.5;
                        s.ang -= dt * 0.7;
                        if s.h <= 0.05 {
                            s.h = 0.0;
                            s.pos = foot + Vec2::new(s.ang.cos(), s.ang.sin()) * (tr.r + 0.12);
                            s.st = Sq::Forage;
                            s.wait = 1.0 + 3.0 * r2;
                            s.goal_h = 0.0;
                        }
                    }
                }
            }
            i += 1;
        }
        // ---------------- hares
        while self.hares.len() < 5 {
            let a = self.rng.range(0.0, 6.283);
            let d = self.rng.range(30.0, 75.0);
            let p = Vec2::new(cam.x + a.cos() * d, cam.z + a.sin() * d);
            let ok = p.x.abs() < HALF - 8.0 && p.y.abs() < HALF - 8.0 && world.aux_at(p.x, p.y)[3] < 0.05 && world.water_level(p.x, p.y) < world.base_h(p.x, p.y) - 0.1 && world.splat_at(p.x, p.y)[0] < 0.2;
            self.hares.push(Hare { pos: if ok { p } else { Vec2::splat(1e5) }, yaw: a, bolt: 0.0, wait: self.rng.range(1.0, 5.0), phase: 0.0, speed: 0.0 });
            if !ok {
                break;
            }
        }
        let mut i = 0;
        while i < self.hares.len() {
            if (self.hares[i].pos - Vec2::new(cam.x, cam.z)).length() > 100.0 {
                self.hares.swap_remove(i);
                continue;
            }
            let (r1, r2) = (self.rng.sf(), self.rng.f());
            let h = &mut self.hares[i];
            let away = h.pos - Vec2::new(veh_pos.x, veh_pos.z);
            let near = away.length();
            if near < 17.0 && loud && h.bolt <= 0.0 {
                h.bolt = 4.0 + 2.0 * r2;
                h.yaw = (-away.y).atan2(away.x) + r1 * 0.5;
            }
            h.wait -= dt;
            let want = if h.bolt > 0.0 {
                h.bolt -= dt;
                // a hare doubles back and forth as it runs
                h.yaw += (self.time * 2.3 + h.phase * 0.1).sin() * 1.4 * dt;
                8.0
            } else if h.wait < 0.0 {
                if h.wait < -0.6 {
                    h.wait = 2.0 + 5.0 * r2;
                    h.yaw += r1 * 1.5;
                }
                1.6
            } else {
                0.0
            };
            h.speed += (want - h.speed) * (dt * 6.0).min(1.0);
            let dir = Vec2::new(h.yaw.cos(), -h.yaw.sin());
            let np = h.pos + dir * h.speed * dt;
            // not into water, not off the map
            if np.x.abs() < HALF - 4.0 && np.y.abs() < HALF - 4.0 && world.water_level(np.x, np.y) < world.base_h(np.x, np.y) - 0.05 {
                h.pos = np;
            } else {
                h.yaw += 2.0;
            }
            h.phase += dt * (3.0 + h.speed * 2.2);
            i += 1;
        }
        // ---------------- small birds
        while self.birds.len() < 16 {
            let Some(a) = self.tree_near(cam, 8.0, 60.0) else { break };
            let p = self.perch_on(a);
            self.birds.push(Bird { from: p, to: p, t: 1.0, dur: 1.0, wait: self.rng.range(0.5, 9.0), phase: self.rng.range(0.0, 6.0), yaw: self.rng.range(0.0, 6.28) });
        }
        let mut i = 0;
        while i < self.birds.len() {
            if (self.birds[i].to - cam).length() > 110.0 {
                self.birds.swap_remove(i);
                continue;
            }
            let flush = (self.birds[i].to - veh_pos).length() < 15.0 && loud && self.birds[i].t >= 1.0;
            let mut next = None;
            if self.birds[i].t >= 1.0 && (self.birds[i].wait <= 0.0 || flush) && self.day > 0.3 {
                let at = self.birds[i].to;
                if let Some(tr) = self.tree_near(at, 6.0, 30.0) {
                    next = Some(self.perch_on(tr));
                }
            }
            let r = self.rng.f();
            let b = &mut self.birds[i];
            b.phase += dt;
            if b.t < 1.0 {
                b.t += dt / b.dur;
                if b.t >= 1.0 {
                    b.wait = 2.0 + 10.0 * r;
                }
            } else {
                b.wait -= dt;
                if let Some(p) = next {
                    b.from = b.to;
                    b.to = p;
                    b.t = 0.0;
                    b.dur = ((b.to - b.from).length() / 9.0).max(0.6);
                    let d = b.to - b.from;
                    b.yaw = (-d.z).atan2(d.x);
                } else if b.wait <= 0.0 {
                    b.wait = 1.0 + 3.0 * r;
                    // look about
                    b.yaw += (r - 0.5) * 2.5;
                }
            }
            i += 1;
        }
        // ---------------- butterflies over open, sunny ground
        if self.day > 0.5 {
            let mut tries = 0;
            while self.flies.len() < 26 && tries < 6 {
                tries += 1;
                let a = self.rng.range(0.0, 6.283);
                let d = self.rng.range(3.0, 28.0);
                let (x, z) = (cam.x + a.cos() * d, cam.z + a.sin() * d);
                if x.abs() > HALF - 4.0 || z.abs() > HALF - 4.0 {
                    continue;
                }
                let aux = world.aux_at(x, z);
                if aux[1] > 0.7 && aux[2] > 0.5 && aux[3] < 0.2 {
                    self.flies.push(Butterfly { home: Vec3::new(x, world.base_h(x, z) + self.rng.range(0.4, 1.3), z), phase: self.rng.range(0.0, 60.0), kind: self.rng.int(3) as u8 });
                }
            }
        }
        let day = self.day;
        self.flies.retain(|f| Vec2::new(f.home.x - cam.x, f.home.z - cam.z).length() < 34.0 && day > 0.4);
        self.hawk += dt * 0.12;
        if self.time > 3.0 && self.time - dt <= 3.0 && std::env::var("DIRT_STATS").is_ok() {
            let up = self.squirrels.iter().filter(|s| s.st != Sq::Forage && s.st != Sq::Run).count();
            eprintln!("wildlife near the camera: {} squirrels ({} on trunks), {} hares, {} small birds, {} butterflies, out of {} trees", self.squirrels.len(), up, self.hares.len(), self.birds.len(), self.flies.len(), self.trees.len());
        }
    }

    pub fn render(&self, m: &WildModels, terrain: &Terrain, cam: Vec3, out: &mut Vec<Dyn>) {
        let none = [1.0, 1.0, 1.0, 0.0];
        // ---------------- squirrels
        for s in &self.squirrels {
            let tr = self.trees[s.tree];
            let sc = 1.3;
            let (body, center) = if matches!(s.st, Sq::Up | Sq::Perch | Sq::Down) {
                // clinging to the bark: belly to the trunk, head up (or down on the way back)
                let rad = Vec3::new(s.ang.cos(), 0.0, s.ang.sin());
                let r = tr.r * (1.0 - 0.75 * s.h / tr.height) + 0.012;
                let p = Vec3::new(tr.pos.x, terrain.ground(tr.pos.x, tr.pos.z) + s.h, tr.pos.z) + rad * r;
                let fwd = if s.st == Sq::Down { Vec3::NEG_Y } else { Vec3::Y };
                let side = fwd.cross(rad);
                let wob = if s.st == Sq::Perch { 0.0 } else { (s.phase * 2.0).sin() * 0.05 };
                (Mat4::from_cols(fwd.extend(0.0), rad.extend(0.0), side.extend(0.0), (p + side * wob).extend(1.0)), p)
            } else {
                let g = terrain.ground(s.pos.x, s.pos.y);
                let hop = if s.st == Sq::Run { (s.phase).sin().abs() * 0.07 } else { 0.0 };
                // sitting up on its haunches to look about
                let sit = if s.st == Sq::Forage { smoothstep(0.3, 0.8, (s.phase * 0.23).sin()) * 0.9 } else { (s.phase).cos() * 0.25 };
                let p = Vec3::new(s.pos.x, g + hop, s.pos.y);
                (Mat4::from_translation(p) * Mat4::from_rotation_y(s.yaw) * Mat4::from_translation(Vec3::new(-0.06, 0.0, 0.0)) * Mat4::from_rotation_z(sit) * Mat4::from_translation(Vec3::new(0.06, 0.0, 0.0)), p)
            };
            if (center - cam).length() > 80.0 {
                continue;
            }
            let body = body * Mat4::from_scale(Vec3::splat(sc));
            out.push(Dyn { model: m.squirrel, inst: Instance::new(body, none), center, radius: 0.4 });
            let flick = (s.phase * 0.9).sin() * 0.18 + if s.st == Sq::Run { -0.9 } else { 0.0 };
            out.push(Dyn { model: m.squirrel_tail, inst: Instance::new(body * Mat4::from_translation(Vec3::new(-0.095, 0.05, 0.0)) * Mat4::from_rotation_z(flick), none), center, radius: 0.4 });
        }
        // ---------------- hares
        for h in &self.hares {
            let g = terrain.ground(h.pos.x, h.pos.y);
            let k = (h.speed / 8.0).min(1.0);
            let hop = (h.phase).sin().abs() * (0.05 + 0.2 * k) * (h.speed * 2.0).min(1.0);
            let pitch = (h.phase).cos() * 0.3 * k;
            let p = Vec3::new(h.pos.x, g + hop, h.pos.y);
            if (p - cam).length() > 90.0 {
                continue;
            }
            out.push(Dyn { model: m.hare, inst: Instance::new(Mat4::from_translation(p) * Mat4::from_rotation_y(h.yaw) * Mat4::from_rotation_z(pitch) * Mat4::from_scale(Vec3::splat(1.15)), none), center: p, radius: 0.6 });
        }
        // ---------------- birds: flap in bursts, glide between them
        let mut flyer = |p: Vec3, yaw: f32, pitch: f32, flap: f32, sc: f32, tint: [f32; 4], out: &mut Vec<Dyn>| {
            let body = Mat4::from_translation(p) * Mat4::from_rotation_y(yaw) * Mat4::from_rotation_z(pitch) * Mat4::from_scale(Vec3::splat(sc));
            out.push(Dyn { model: m.bird, inst: Instance::new(body, tint), center: p, radius: 0.3 * sc });
            for sgn in [-1.0f32, 1.0] {
                // the left wing is the right one turned over
                let w = body * Mat4::from_translation(Vec3::new(0.01, 0.012, sgn * 0.016)) * Mat4::from_rotation_x(if sgn < 0.0 { std::f32::consts::PI } else { 0.0 }) * Mat4::from_rotation_x(-flap * sgn * sgn);
                out.push(Dyn { model: m.wing, inst: Instance::new(w, tint), center: p, radius: 0.3 * sc });
            }
        };
        for b in &self.birds {
            let (p, pitch, flap) = if b.t < 1.0 {
                let t = smoothstep(0.0, 1.0, b.t);
                let mut p = b.from.lerp(b.to, t);
                // bounding flight: a few beats up, wings shut, a shallow dip
                let beat = (b.phase * 3.2).sin();
                p.y += (b.t * std::f32::consts::PI).sin() * 1.2 + beat * 0.12;
                let flap = if beat > -0.2 { (b.phase * 55.0).sin() * 1.1 } else { 1.35 };
                (p, beat * 0.2, flap)
            } else {
                // perched: wings folded along the back, a little bob
                (b.to + Vec3::Y * ((b.phase * 5.0).sin().max(0.8) - 0.8) * 0.05, 0.15, 1.45)
            };
            if (p - cam).length() > 100.0 {
                continue;
            }
            flyer(p, b.yaw, pitch, flap, 1.25, none, out);
        }
        // the hawk: wide slow circles high over the forest
        {
            let c = Vec3::new(cam.x * 0.6, 0.0, cam.z * 0.6);
            let a = self.hawk;
            let p = c + Vec3::new(a.cos() * 70.0, terrain.ground(c.x, c.z) + 75.0 + (a * 2.3).sin() * 6.0, a.sin() * 70.0);
            flyer(p, -a - std::f32::consts::FRAC_PI_2, 0.0, 0.12 + (self.time * 0.7).sin() * 0.05, 7.5, [0.55, 0.42, 0.32, 0.0], out);
        }
        // ---------------- butterflies
        for f in &self.flies {
            let t = self.time * 0.6 + f.phase;
            let p = f.home + Vec3::new((t * 0.9).sin() * 1.6 + (t * 2.3).sin() * 0.4, (t * 1.7).sin() * 0.3 + (t * 5.1).sin() * 0.08, (t * 0.7).cos() * 1.6 + (t * 2.9).cos() * 0.4);
            let yaw = -((t * 0.7).sin() * -1.12 + (t * 2.9).sin() * -1.16).atan2((t * 0.9).cos() * 1.44 + (t * 2.3).cos() * 0.92);
            let flap = (self.time * 24.0 + f.phase * 7.0).sin() * 1.1 + 0.25;
            let tint = [[1.0, 1.0, 0.95, 0.0], [1.0, 0.85, 0.2, 0.0], [1.0, 0.45, 0.12, 0.0]][f.kind as usize % 3];
            let base = Mat4::from_translation(p) * Mat4::from_rotation_y(yaw) * Mat4::from_scale(Vec3::splat(1.5));
            for sgn in [-1.0f32, 1.0] {
                let w = base * Mat4::from_rotation_x(if sgn < 0.0 { std::f32::consts::PI } else { 0.0 }) * Mat4::from_rotation_x(-flap);
                out.push(Dyn { model: m.butterfly, inst: Instance::new(w, tint), center: p, radius: 0.1 });
            }
        }
    }
}

//! Village life: people strolling, chopping wood and sitting on benches, chickens, a dog.
use crate::mesh::*;
use crate::render::{Instance, ModelDesc, Renderer};
use crate::scene::Dyn;
use crate::terrain::Terrain;
use crate::texgen::*;
use crate::util::*;
use crate::vehicle::Vehicle;
use crate::world::{PropKind, World};
use glam::{Mat4, Vec2, Vec3};

pub struct NpcModels {
    torso: [usize; 4],
    arm: [usize; 4],
    leg: [usize; 4],
    axe: usize,
    chicken: [usize; 2],
    dog_body: usize,
    dog_leg: usize,
}

const SKIN: [f32; 3] = [0.55, 0.36, 0.26];

fn op(b: MeshBuilder) -> ModelDesc {
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}

/// Torso + head. Origin at the hip joint height centre; +X is forward.
fn torso(v: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let woman = v >= 2;
    let coat = [rgb(0.09, 0.09, 0.1), rgb(0.2, 0.22, 0.13), rgb(0.16, 0.25, 0.42), rgb(0.3, 0.17, 0.1)][v];
    b.mat(L_CANVAS, M_DEFAULT, coat, 0.0);
    b.uv_scale = 2.0;
    // trunk: a padded jacket over hips, waist, chest and shoulders
    let sh = if woman { 0.185 } else { 0.215 };
    b.loft(
        &[(Vec3::new(0.0, -0.06, 0.0), 0.02, 0.02), (Vec3::new(0.0, -0.03, 0.0), 0.165, 0.11), (Vec3::new(0.0, 0.12, 0.0), 0.17, 0.115), (Vec3::new(0.005, 0.32, 0.0), 0.19, 0.13), (Vec3::new(0.0, 0.47, 0.0), sh, 0.12), (Vec3::new(0.0, 0.555, 0.0), sh * 0.8, 0.1), (Vec3::new(0.0, 0.6, 0.0), 0.075, 0.07), (Vec3::new(0.0, 0.615, 0.0), 0.02, 0.02)],
        Vec3::Z,
        20,
        22,
    );
    if woman {
        // long skirt
        let skirt = [rgb(0.25, 0.12, 0.2), rgb(0.12, 0.12, 0.14)][v - 2];
        b.mat(L_CANVAS, M_DEFAULT, skirt, 0.0);
        b.lathe(&[(0.28, -0.62), (0.27, -0.5), (0.22, -0.22), (0.18, 0.0), (0.17, 0.08)], 22, false);
    }
    // neck and head
    b.mat(L_WHITE, M_DEFAULT, rgb(SKIN[0], SKIN[1], SKIN[2]), 0.6);
    b.cyl(Vec3::new(0.0, 0.58, 0.0), Vec3::new(0.005, 0.69, 0.0), 0.052, 0.048, 14, false, false);
    // the skull is wider at the back, the face narrows to the chin
    b.ellipsoid(Vec3::new(0.01, 0.77, 0.0), Vec3::new(0.1, 0.12, 0.088), 24, 16, |d| -0.1 * (d.x.max(0.0) * (-d.y).max(0.0)) + 0.04 * (-d.x).max(0.0));
    // nose, brow, ears
    b.loft(&[(Vec3::new(0.09, 0.795, 0.0), 0.008, 0.008), (Vec3::new(0.108, 0.775, 0.0), 0.014, 0.012), (Vec3::new(0.12, 0.748, 0.0), 0.02, 0.016), (Vec3::new(0.108, 0.735, 0.0), 0.012, 0.008)], Vec3::Z, 10, 8);
    for sd in [-1.0f32, 1.0] {
        b.ellipsoid(Vec3::new(0.0, 0.765, sd * 0.09), Vec3::new(0.022, 0.032, 0.012), 10, 8, |_| 0.0);
    }
    // eyes
    let skin = b.col;
    b.mat(L_WHITE, M_DEFAULT, rgb(0.05, 0.04, 0.035), 0.35);
    for sd in [-1.0f32, 1.0] {
        b.ellipsoid(Vec3::new(0.094, 0.79, sd * 0.034), Vec3::new(0.008, 0.008, 0.012), 8, 6, |_| 0.0);
    }
    b.mat(L_WHITE, M_DEFAULT, skin, 0.6);
    match v {
        0 => {
            // flat cap
            b.mat(L_CANVAS, M_DEFAULT, rgb(0.1, 0.1, 0.11), 0.0);
            b.ellipsoid(Vec3::new(0.0, 0.86, 0.0), Vec3::new(0.115, 0.05, 0.105), 20, 10, |_| 0.0);
            b.rbox(Vec3::new(0.12, 0.835, 0.0), Vec3::new(0.05, 0.008, 0.07), 0.006);
        }
        1 => {
            // fur hat with ear flaps
            b.mat(L_CANVAS, M_DEFAULT, rgb(0.17, 0.12, 0.08), 0.0);
            b.ellipsoid(Vec3::new(0.0, 0.85, 0.0), Vec3::new(0.12, 0.08, 0.115), 20, 12, |_| 0.0);
            for s in [-1.0f32, 1.0] {
                b.rbox(Vec3::new(-0.01, 0.77, s * 0.1), Vec3::new(0.05, 0.06, 0.02), 0.015);
            }
        }
        _ => {
            // head scarf tied under the chin
            let c = if v == 2 { rgb(0.85, 0.85, 0.8) } else { rgb(0.55, 0.08, 0.07) };
            b.mat(L_CANVAS, M_DEFAULT, c, 0.0);
            b.ellipsoid(Vec3::new(-0.02, 0.79, 0.0), Vec3::new(0.115, 0.135, 0.11), 26, 18, |d| -0.25 * crate::util::smoothstep(0.25, 0.45, d.x));
            b.rbox(Vec3::new(0.06, 0.64, 0.0), Vec3::new(0.03, 0.035, 0.04), 0.015);
        }
    }
    op(b)
}

/// Arm hanging down from the shoulder pivot at the origin.
fn arm(v: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let coat = [rgb(0.09, 0.09, 0.1), rgb(0.2, 0.22, 0.13), rgb(0.16, 0.25, 0.42), rgb(0.3, 0.17, 0.1)][v];
    b.mat(L_CANVAS, M_DEFAULT, coat, 0.0);
    b.uv_scale = 2.0;
    // shoulder, upper arm, elbow, forearm, cuff
    b.loft(&[(Vec3::new(0.0, 0.05, 0.0), 0.02, 0.02), (Vec3::new(0.0, 0.02, 0.0), 0.058, 0.062), (Vec3::new(0.0, -0.14, 0.0), 0.055, 0.058), (Vec3::new(-0.004, -0.28, 0.0), 0.048, 0.05), (Vec3::new(0.006, -0.42, 0.0), 0.047, 0.05), (Vec3::new(0.01, -0.54, 0.0), 0.043, 0.046), (Vec3::new(0.01, -0.55, 0.0), 0.02, 0.02)], Vec3::Z, 14, 18);
    b.mat(L_WHITE, M_DEFAULT, rgb(SKIN[0], SKIN[1], SKIN[2]), 0.6);
    // a loosely closed hand
    b.loft(&[(Vec3::new(0.01, -0.53, 0.0), 0.012, 0.02), (Vec3::new(0.012, -0.56, 0.0), 0.02, 0.034), (Vec3::new(0.02, -0.61, 0.0), 0.024, 0.042), (Vec3::new(0.03, -0.655, 0.0), 0.02, 0.034), (Vec3::new(0.034, -0.67, 0.0), 0.008, 0.012)], Vec3::Z, 12, 12);
    op(b)
}

/// Leg hanging down from the hip pivot at the origin (0.86 m to the sole).
fn leg(v: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let (trouser, boot) = [(rgb(0.1, 0.1, 0.11), rgb(0.025, 0.025, 0.025)), (rgb(0.16, 0.17, 0.12), rgb(0.03, 0.03, 0.03)), (rgb(0.3, 0.24, 0.2), rgb(0.12, 0.12, 0.12)), (rgb(0.2, 0.18, 0.17), rgb(0.1, 0.1, 0.1))][v];
    b.mat(L_CANVAS, M_DEFAULT, trouser, 0.0);
    b.uv_scale = 2.0;
    // thigh and knee, the trouser tucked into the boot
    b.loft(&[(Vec3::new(0.0, 0.05, 0.0), 0.02, 0.02), (Vec3::new(0.0, 0.02, 0.0), 0.082, 0.09), (Vec3::new(0.0, -0.2, 0.0), 0.074, 0.08), (Vec3::new(0.008, -0.4, 0.0), 0.062, 0.066), (Vec3::new(0.0, -0.5, 0.0), 0.06, 0.062)], Vec3::Z, 14, 14);
    // tall boot: shaft, ankle, and a foot with a heel and a rounded toe
    b.mat(L_RUBBER, M_DEFAULT, boot, 0.5);
    b.loft(&[(Vec3::new(0.0, -0.44, 0.0), 0.066, 0.07), (Vec3::new(0.0, -0.46, 0.0), 0.068, 0.072), (Vec3::new(-0.004, -0.62, 0.0), 0.06, 0.064), (Vec3::new(0.0, -0.76, 0.0), 0.054, 0.06), (Vec3::new(0.0, -0.8, 0.0), 0.052, 0.058)], Vec3::Z, 14, 12);
    b.loft(&[(Vec3::new(-0.075, -0.825, 0.0), 0.01, 0.01), (Vec3::new(-0.06, -0.82, 0.0), 0.046, 0.04), (Vec3::new(0.0, -0.815, 0.0), 0.054, 0.046), (Vec3::new(0.08, -0.825, 0.0), 0.056, 0.036), (Vec3::new(0.14, -0.832, 0.0), 0.05, 0.028), (Vec3::new(0.168, -0.838, 0.0), 0.03, 0.018), (Vec3::new(0.175, -0.84, 0.0), 0.008, 0.006)], Vec3::Z, 14, 14);
    op(b)
}

fn axe() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_PLANKS, M_DEFAULT, rgb(0.6, 0.5, 0.38), 0.0);
    b.cyl(Vec3::new(0.0, -0.6, 0.0), Vec3::new(0.55, -0.6, 0.0), 0.016, 0.014, 6, true, true);
    b.mat(L_WHITE, M_METAL, rgb(0.35, 0.35, 0.36), 0.4);
    b.rbox(Vec3::new(0.55, -0.66, 0.0), Vec3::new(0.035, 0.09, 0.014), 0.008);
    op(b)
}

fn chicken(v: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    let col = if v == 0 { rgb(0.8, 0.78, 0.72) } else { rgb(0.42, 0.24, 0.12) };
    b.mat(L_CANVAS, M_DEFAULT, col, 0.0);
    b.uv_scale = 4.0;
    // one skin from tail to breast, up the neck and over the head
    b.loft(&[(Vec3::new(-0.16, 0.24, 0.0), 0.01, 0.01), (Vec3::new(-0.12, 0.215, 0.0), 0.055, 0.06), (Vec3::new(-0.03, 0.195, 0.0), 0.086, 0.1), (Vec3::new(0.06, 0.2, 0.0), 0.08, 0.095), (Vec3::new(0.105, 0.26, 0.0), 0.048, 0.055), (Vec3::new(0.13, 0.33, 0.0), 0.03, 0.034), (Vec3::new(0.148, 0.38, 0.0), 0.034, 0.04), (Vec3::new(0.165, 0.4, 0.0), 0.012, 0.014)], Vec3::Z, 18, 26);
    // tail fan
    for k in -1i32..=1 {
        b.with(translate(-0.12, 0.25, k as f32 * 0.025) * Mat4::from_rotation_z(2.3 + k.abs() as f32 * 0.15), |b| b.rbox(Vec3::new(0.06, 0.0, 0.0), Vec3::new(0.07, 0.012, 0.022), 0.008));
    }
    b.mat(L_WHITE, M_DEFAULT, rgb(0.6, 0.04, 0.03), 0.5);
    b.rbox(Vec3::new(0.15, 0.425, 0.0), Vec3::new(0.025, 0.016, 0.006), 0.005);
    b.rbox(Vec3::new(0.17, 0.345, 0.0), Vec3::new(0.008, 0.016, 0.006), 0.004);
    b.mat(L_WHITE, M_DEFAULT, rgb(0.6, 0.42, 0.1), 0.5);
    b.cyl(Vec3::new(0.18, 0.375, 0.0), Vec3::new(0.215, 0.365, 0.0), 0.011, 0.002, 5, false, false);
    for s in [-1.0f32, 1.0] {
        b.cyl(Vec3::new(0.0, 0.12, s * 0.035), Vec3::new(0.0, 0.0, s * 0.035), 0.008, 0.007, 4, false, false);
        b.rbox(Vec3::new(0.02, 0.006, s * 0.035), Vec3::new(0.03, 0.005, 0.015), 0.003);
    }
    op(b)
}

/// A laika: wedge head, pricked ears, deep chest, tail curled over the back. One skin from rump to nose.
fn dog_body() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_CANVAS, M_DEFAULT, rgb(1.0, 1.0, 1.0), 0.92);
    b.uv_scale = 6.0;
    let first = b.mesh.verts.len();
    b.loft(
        &[
            (Vec3::new(-0.365, 0.04, 0.0), 0.0005, 0.0005),
            (Vec3::new(-0.34, 0.03, 0.0), 0.07, 0.085),
            (Vec3::new(-0.24, 0.015, 0.0), 0.092, 0.112),
            (Vec3::new(-0.08, 0.012, 0.0), 0.084, 0.098),
            (Vec3::new(0.09, -0.012, 0.0), 0.098, 0.128),
            (Vec3::new(0.22, -0.005, 0.0), 0.094, 0.132),
            (Vec3::new(0.3, 0.06, 0.0), 0.072, 0.1),
            (Vec3::new(0.36, 0.15, 0.0), 0.056, 0.074),
            (Vec3::new(0.415, 0.215, 0.0), 0.064, 0.07),
            (Vec3::new(0.47, 0.232, 0.0), 0.066, 0.066),
            (Vec3::new(0.52, 0.212, 0.0), 0.046, 0.046),
            (Vec3::new(0.58, 0.198, 0.0), 0.032, 0.034),
            (Vec3::new(0.63, 0.192, 0.0), 0.024, 0.026),
            (Vec3::new(0.642, 0.19, 0.0), 0.0005, 0.0005),
        ],
        Vec3::Z,
        22,
        56,
    );
    // pricked ears
    for s in [-1.0f32, 1.0] {
        b.loft(&[(Vec3::new(0.435, 0.27, s * 0.04), 0.03, 0.014), (Vec3::new(0.432, 0.31, s * 0.048), 0.022, 0.01), (Vec3::new(0.428, 0.355, s * 0.054), 0.004, 0.003)], Vec3::Z, 10, 8);
    }
    // the tail: a thick brush curled forward over the back
    let tail: Vec<Vec3> = (0..=10).map(|i| {
        let a = i as f32 / 10.0 * 3.6;
        Vec3::new(-0.33 - 0.1 * a.sin() + 0.035 * a, 0.1 + 0.115 * (1.0 - a.cos()), 0.012 * a)
    }).collect();
    b.tube(&tail, &|i| 0.036 * (1.0 - (i as f32 / 10.0).powi(3) * 0.75), 12, true);
    // grey-brown saddle and mask, cream chest, belly and muzzle
    for v in &mut b.mesh.verts[first..] {
        let n = Vec3::from(v.nrm);
        let p = Vec3::from(v.pos);
        let top = smoothstep(-0.25, 0.45, n.y + (p.x * 23.0).sin() * 0.08);
        let face = smoothstep(0.5, 0.6, p.x) * smoothstep(0.225, 0.2, p.y);
        let k = (top * (1.0 - face)).clamp(0.0, 1.0);
        let c = Vec3::new(0.8, 0.66, 0.46).lerp(Vec3::new(0.42, 0.21, 0.08), k);
        v.color = [(c.x * 255.0) as u8, (c.y * 255.0) as u8, (c.z * 255.0) as u8, 255];
    }
    b.mat(L_WHITE, M_DEFAULT, rgb(0.015, 0.015, 0.015), 0.3);
    b.ellipsoid(Vec3::new(0.644, 0.196, 0.0), Vec3::new(0.014, 0.014, 0.018), 10, 8, |_| 0.0);
    for s in [-1.0f32, 1.0] {
        b.ellipsoid(Vec3::new(0.497, 0.238, s * 0.043), Vec3::new(0.008, 0.009, 0.007), 8, 6, |_| 0.0);
    }
    op(b)
}

fn dog_leg() -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(L_CANVAS, M_DEFAULT, rgb(0.74, 0.6, 0.42), 0.92);
    b.uv_scale = 6.0;
    // shoulder / thigh muscle, the joint, a slim shank and the paw
    b.loft(&[(Vec3::new(0.0, 0.06, 0.0), 0.012, 0.012), (Vec3::new(0.0, 0.03, 0.0), 0.04, 0.052), (Vec3::new(0.004, -0.1, 0.0), 0.034, 0.044), (Vec3::new(-0.01, -0.2, 0.0), 0.024, 0.028), (Vec3::new(0.0, -0.31, 0.0), 0.02, 0.022), (Vec3::new(0.008, -0.365, 0.0), 0.022, 0.024)], Vec3::Z, 12, 16);
    b.loft(&[(Vec3::new(-0.02, -0.375, 0.0), 0.006, 0.006), (Vec3::new(-0.01, -0.372, 0.0), 0.024, 0.02), (Vec3::new(0.022, -0.376, 0.0), 0.03, 0.02), (Vec3::new(0.048, -0.382, 0.0), 0.024, 0.014), (Vec3::new(0.058, -0.385, 0.0), 0.006, 0.004)], Vec3::Z, 12, 10);
    op(b)
}

impl NpcModels {
    pub fn build(r: &mut Renderer) -> NpcModels {
        let mut ids = |f: &dyn Fn(usize) -> ModelDesc, r: &mut Renderer| -> [usize; 4] { [r.add_model(&f(0)), r.add_model(&f(1)), r.add_model(&f(2)), r.add_model(&f(3))] };
        NpcModels {
            torso: ids(&torso, r),
            arm: ids(&arm, r),
            leg: ids(&leg, r),
            axe: r.add_model(&axe()),
            chicken: [r.add_model(&chicken(0)), r.add_model(&chicken(1))],
            dog_body: r.add_model(&dog_body()),
            dog_leg: r.add_model(&dog_leg()),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Act {
    Stroll,
    Chop,
    Sit,
}

struct Person {
    v: usize,
    act: Act,
    /// position along the village road and signed lateral offset (strollers)
    s: f32,
    lat: f32,
    target_s: f32,
    target_lat: f32,
    wait: f32,
    pos: Vec2,
    yaw: f32,
    phase: f32,
    moving: f32,
    look: f32,
}

struct Chicken {
    v: usize,
    home: Vec2,
    pos: Vec2,
    target: Vec2,
    yaw: f32,
    wait: f32,
    phase: f32,
    panic: f32,
}

struct Dog {
    home: Vec2,
    pos: Vec2,
    yaw: f32,
    phase: f32,
    speed: f32,
    alert: f32,
}

pub struct Npcs {
    people: Vec<Person>,
    chickens: Vec<Chicken>,
    dog: Dog,
    rng: Rng,
    s_range: (f32, f32),
    /// audio cues for this frame (already attenuated by distance to the listener)
    pub bark: f32,
    pub cluck: f32,
    pub chop_seq: u32,
    pub chop_gain: f32,
}

const SIDE_NEAR: f32 = 3.5;
const SIDE_FAR: f32 = 5.7;

impl Npcs {
    pub fn new(world: &World) -> Npcs {
        let mut rng = Rng::new(4242);
        let road = &world.roads[0];
        let s_range = (-56.0f32, 52.0f32);
        let mut people = Vec::new();
        for k in 0..5 {
            let s = rng.range(s_range.0, s_range.1);
            let lat = if rng.chance(0.5) { 1.0 } else { -1.0 } * rng.range(SIDE_NEAR, SIDE_FAR);
            people.push(Person { v: [0, 2, 1, 3, 2][k], act: Act::Stroll, s, lat, target_s: s, target_lat: lat, wait: rng.range(0.0, 4.0), pos: Vec2::ZERO, yaw: 0.0, phase: rng.f() * 6.0, moving: 0.0, look: 0.0 });
        }
        // a wood chopper at the first wood pile, women on the benches of the first two houses
        let mut benches = 0;
        let mut chopper = false;
        let mut homes: Vec<Vec2> = Vec::new();
        for p in &world.props {
            let fwd = Vec2::new(p.yaw.sin(), p.yaw.cos()); // local +z in world xz
            let right = Vec2::new(p.yaw.cos(), -p.yaw.sin()); // local +x
            let c = Vec2::new(p.pos.x, p.pos.z);
            match p.kind {
                PropKind::House if benches < 2 => {
                    let q = c + right * (-1.6 + benches as f32 * 0.5) + fwd * (3.2 + 0.52);
                    people.push(Person { v: 2 + benches, act: Act::Sit, s: 0.0, lat: 0.0, target_s: 0.0, target_lat: 0.0, wait: 0.0, pos: q, yaw: (-fwd.y).atan2(fwd.x), phase: rng.f() * 6.0, moving: 0.0, look: 0.0 });
                    homes.push(c + right * 2.0 + fwd * 7.5);
                    benches += 1;
                }
                PropKind::WoodPile if !chopper => {
                    let q = c + Vec2::new(1.9, 0.6);
                    people.push(Person { v: 1, act: Act::Chop, s: 0.0, lat: 0.0, target_s: 0.0, target_lat: 0.0, wait: 0.0, pos: q, yaw: ((c - q).y * -1.0).atan2((c - q).x), phase: 0.0, moving: 0.0, look: 0.0 });
                    chopper = true;
                }
                _ => {}
            }
        }
        // The human figures are switched off: they were too crude to share a frame with the rest
        // of the scene. The village shows its life through smoke, washing, lit windows and animals.
        people.clear();
        let mut chickens = Vec::new();
        for (k, h) in homes.iter().enumerate() {
            for j in 0..4 {
                let pos = *h + Vec2::new(rng.sf(), rng.sf()) * 2.5;
                chickens.push(Chicken { v: (k + j) % 2, home: *h, pos, target: pos, yaw: rng.range(0.0, 6.28), wait: rng.range(0.0, 3.0), phase: rng.f() * 6.0, panic: 0.0 });
            }
        }
        let (dp, dt) = road.path.at(18.0);
        let dog_home = dp + Vec2::new(-dt.y, dt.x) * 5.4;
        let dog = Dog { home: dog_home, pos: dog_home, yaw: 0.0, phase: 0.0, speed: 0.0, alert: 0.0 };
        let mut n = Npcs { people, chickens, dog, rng, s_range, bark: 0.0, cluck: 0.0, chop_seq: 0, chop_gain: 0.0 };
        for i in 0..n.people.len() {
            if n.people[i].act == Act::Stroll {
                let (p, t) = road.path.at(n.people[i].s);
                n.people[i].pos = p + Vec2::new(-t.y, t.x) * n.people[i].lat;
            }
        }
        n
    }

    pub fn update(&mut self, dt: f32, veh: &Vehicle, world: &World, listener: Vec3) {
        let road = &world.roads[0];
        let vp = Vec2::new(veh.pos.x, veh.pos.z);
        let vf = Vec2::new(veh.forward().x, veh.forward().z).normalize_or_zero();
        let vspeed = veh.speed_fwd.abs();
        let lp = Vec2::new(listener.x, listener.z);
        let gain = |p: Vec2| -> f32 { 1.0 / (1.0 + ((p - lp).length() / 9.0).powi(2)) };
        // distance from a point to the truck's centre line (a 8 m segment)
        let truck_dist = |p: Vec2| -> (f32, Vec2) {
            let a = vp - vf * 4.2;
            let b = vp + vf * 3.8;
            let (d, t) = seg_dist(p, a, b);
            let q = a + (b - a) * t;
            (d, (p - q).normalize_or(Vec2::new(-vf.y, vf.x)))
        };
        // ---------------- people
        self.chop_gain = 0.0;
        for i in 0..self.people.len() {
            let mut p = std::mem::replace(&mut self.people[i], Person { v: 0, act: Act::Sit, s: 0.0, lat: 0.0, target_s: 0.0, target_lat: 0.0, wait: 0.0, pos: Vec2::ZERO, yaw: 0.0, phase: 0.0, moving: 0.0, look: 0.0 });
            let (td, away) = truck_dist(p.pos);
            let to_truck = vp - p.pos;
            match p.act {
                Act::Stroll => {
                    let danger = td < 7.5 && vspeed > 0.6;
                    if danger {
                        // step well clear of the road and watch the truck go by
                        p.target_lat = p.lat.signum() * SIDE_FAR.max(p.lat.abs());
                        if p.lat.abs() < 2.9 {
                            p.target_lat = if away.dot(Vec2::new(-vf.y, vf.x)) * p.lat.signum() >= 0.0 { p.lat.signum() * SIDE_FAR } else { -p.lat.signum() * SIDE_FAR };
                        }
                        p.wait = p.wait.max(1.5);
                    }
                    let mut speed = 0.0;
                    let d_lat = p.target_lat - p.lat;
                    if p.wait > 0.0 && !(danger && d_lat.abs() > 0.1) {
                        p.wait -= dt;
                    } else {
                        let ds = p.target_s - p.s;
                        let walk = if danger { 2.6 } else { 1.15 };
                        let step_s = ds.clamp(-walk * dt, walk * dt);
                        let step_l = d_lat.clamp(-walk * dt, walk * dt);
                        // cross the road briskly, do not dawdle in the ruts
                        p.s += if d_lat.abs() > 0.2 && p.lat.abs() < SIDE_NEAR - 0.2 { step_s * 0.3 } else { step_s };
                        p.lat += step_l;
                        speed = (step_s.abs() + step_l.abs()) / dt.max(1e-4);
                        if ds.abs() < 0.1 && d_lat.abs() < 0.1 {
                            // arrived: linger, then pick somewhere new
                            p.wait = self.rng.range(2.5, 9.0);
                            p.target_s = (p.s + self.rng.sf() * 34.0).clamp(self.s_range.0, self.s_range.1);
                            let side = if self.rng.chance(0.3) { -p.lat.signum() } else { p.lat.signum() };
                            p.target_lat = side * self.rng.range(SIDE_NEAR, SIDE_FAR);
                        }
                    }
                    let (c, t) = road.path.at(p.s);
                    let np = c + Vec2::new(-t.y, t.x) * p.lat;
                    let vel = np - p.pos;
                    if speed > 0.2 && vel.length() > 1e-4 {
                        let want = (-vel.y).atan2(vel.x);
                        p.yaw = turn_to(p.yaw, want, 7.0 * dt);
                    } else if to_truck.length() < 22.0 && vspeed > 0.5 {
                        p.yaw = turn_to(p.yaw, (-to_truck.y).atan2(to_truck.x), 3.0 * dt);
                    }
                    p.pos = np;
                    p.moving = lerp(p.moving, saturate(speed / 1.1), damp(8.0, dt));
                    p.phase += speed * dt * 3.4;
                }
                Act::Chop => {
                    p.phase += dt * 3.1;
                    let cyc = p.phase / std::f32::consts::TAU;
                    if (cyc - dt * 3.1 / std::f32::consts::TAU).fract() < 0.62 && cyc.fract() >= 0.62 {
                        self.chop_seq = self.chop_seq.wrapping_add(1);
                    }
                    self.chop_gain = gain(p.pos);
                }
                Act::Sit => {
                    p.phase += dt;
                    // follow the truck with the head
                    let rel = (-to_truck.y).atan2(to_truck.x) - p.yaw;
                    let rel = (rel + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                    let want = if to_truck.length() < 30.0 { rel.clamp(-1.0, 1.0) } else { 0.0 };
                    p.look += (want - p.look) * damp(3.0, dt);
                }
            }
            // never let anyone end up under the truck
            let (td2, away2) = truck_dist(p.pos);
            if td2 < 1.9 && p.act == Act::Stroll {
                p.pos += away2 * (1.9 - td2);
            }
            let _ = away;
            self.people[i] = p;
        }
        // ---------------- chickens
        let mut cluck = 0.0f32;
        for c in &mut self.chickens {
            let (td, away) = truck_dist(c.pos);
            if td < 6.0 && vspeed > 0.5 {
                c.panic = 1.5;
                c.target = c.pos + away * 5.0;
            }
            c.panic = (c.panic - dt).max(0.0);
            let d = c.target - c.pos;
            let speed = if c.panic > 0.0 { 3.2 } else { 0.55 };
            if d.length() > 0.08 {
                let step = d.normalize() * speed * dt;
                c.pos += if step.length() > d.length() { d } else { step };
                c.yaw = turn_to(c.yaw, (-d.y).atan2(d.x), 10.0 * dt);
                c.phase += dt * speed * 9.0;
            } else {
                c.wait -= dt;
                c.phase += dt * 5.0;
                if c.wait <= 0.0 {
                    c.wait = self.rng.range(1.0, 5.0);
                    c.target = c.home + Vec2::new(self.rng.sf(), self.rng.sf()) * 3.2;
                }
            }
            if td < 2.0 {
                c.pos += away * (2.0 - td);
            }
            cluck = cluck.max(gain(c.pos) * (0.35 + c.panic));
        }
        self.cluck = cluck;
        // ---------------- the dog: guards its gate, runs out to bark at passing trucks
        let d = &mut self.dog;
        let to = vp - d.pos;
        let near = (vp - d.home).length() < 55.0 && vspeed > 1.0;
        d.alert = (d.alert + if near { dt * 2.0 } else { -dt * 0.5 }).clamp(0.0, 1.0);
        let goal = if d.alert > 0.3 {
            // run alongside, a few metres off the truck's flank
            let side = Vec2::new(-vf.y, vf.x);
            let s = if (d.pos - vp).dot(side) >= 0.0 { 1.0 } else { -1.0 };
            vp + side * s * 4.2 + vf * 1.0
        } else {
            d.home
        };
        let gd = goal - d.pos;
        let want_speed = if gd.length() > 0.6 { (gd.length() * 1.5).min(if d.alert > 0.3 { 7.5 } else { 2.2 }) } else { 0.0 };
        d.speed += (want_speed - d.speed).clamp(-9.0 * dt, 9.0 * dt);
        if gd.length() > 0.05 && d.speed > 0.05 {
            d.pos += gd.normalize() * d.speed * dt;
            d.yaw = turn_to(d.yaw, (-gd.y).atan2(gd.x), 8.0 * dt);
        } else if to.length() < 40.0 {
            d.yaw = turn_to(d.yaw, (-to.y).atan2(to.x), 4.0 * dt);
        }
        let (td, away) = truck_dist(d.pos);
        if td < 2.3 {
            d.pos += away * (2.3 - td);
        }
        d.phase += dt * (2.0 + d.speed * 3.2);
        self.bark = if d.alert > 0.3 { gain(d.pos) } else { 0.0 };
    }

    pub fn render(&self, m: &NpcModels, terrain: &Terrain, out: &mut Vec<Dyn>) {
        let none = [1.0, 1.0, 1.0, 0.0];
        for p in &self.people {
            let g = terrain.ground(p.pos.x, p.pos.y);
            let sit = p.act == Act::Sit;
            let hip = if sit { 0.56 } else { 0.86 + (p.phase * 2.0).sin().abs() * 0.02 * p.moving };
            let base = Mat4::from_translation(Vec3::new(p.pos.x, g + hip, p.pos.y)) * Mat4::from_rotation_y(p.yaw);
            let center = Vec3::new(p.pos.x, g + 0.9, p.pos.y);
            let mut push = |model: usize, mat: Mat4| out.push(Dyn { model, inst: Instance::new(mat, none), center, radius: 1.3 });
            let breathe = (p.phase * 0.7).sin() * 0.01;
            let lean = if p.act == Act::Chop { 0.25 + (p.phase).sin().max(0.0) * 0.25 } else { 0.0 };
            let torso = base * Mat4::from_rotation_z(-lean) * Mat4::from_rotation_y(p.look * 0.6);
            push(m.torso[p.v], torso * Mat4::from_translation(Vec3::new(0.0, breathe, 0.0)));
            let swing = (p.phase).sin() * 0.55 * p.moving;
            for (s, sgn) in [(-1.0f32, 1.0f32), (1.0, -1.0)] {
                // legs
                let la = if sit { 1.45 } else { swing * sgn };
                push(m.leg[p.v], base * Mat4::from_translation(Vec3::new(0.0, 0.0, s * 0.09)) * Mat4::from_rotation_z(la));
                // arms
                let mut aa = if sit { -0.5 } else { -swing * sgn * 0.7 };
                if p.act == Act::Chop {
                    // both hands raise the axe and bring it down
                    let k = (p.phase).sin();
                    aa = -1.5 - k * 1.1;
                }
                push(m.arm[p.v], torso * Mat4::from_translation(Vec3::new(0.0, 0.5, s * 0.25)) * Mat4::from_rotation_z(-aa) * Mat4::from_rotation_x(if p.act == Act::Chop { -s * 0.25 } else { 0.0 }));
                if p.act == Act::Chop && s > 0.0 {
                    let k = (p.phase).sin();
                    push(m.axe, torso * Mat4::from_translation(Vec3::new(0.0, 0.5, 0.0)) * Mat4::from_rotation_z(1.5 + k * 1.1));
                }
            }
        }
        for c in &self.chickens {
            let g = terrain.ground(c.pos.x, c.pos.y);
            let peck = if c.panic > 0.0 { 0.0 } else { ((c.phase * 0.6).sin() - 0.55).max(0.0) * 2.0 };
            let hop = if c.panic > 0.0 { (c.phase).sin().abs() * 0.08 } else { 0.0 };
            let mat = Mat4::from_translation(Vec3::new(c.pos.x, g + hop, c.pos.y)) * Mat4::from_rotation_y(c.yaw) * Mat4::from_translation(Vec3::new(0.0, 0.1, 0.0)) * Mat4::from_rotation_z(-peck) * Mat4::from_translation(Vec3::new(0.0, -0.1, 0.0));
            out.push(Dyn { model: m.chicken[c.v], inst: Instance::new(mat, none), center: Vec3::new(c.pos.x, g + 0.2, c.pos.y), radius: 0.5 });
        }
        {
            let d = &self.dog;
            let g = terrain.ground(d.pos.x, d.pos.y);
            let run = saturate(d.speed / 3.0);
            let bob = (d.phase * 2.0).sin() * 0.03 * run;
            let base = Mat4::from_translation(Vec3::new(d.pos.x, g + 0.42 + bob, d.pos.y)) * Mat4::from_rotation_y(d.yaw);
            let center = Vec3::new(d.pos.x, g + 0.4, d.pos.y);
            out.push(Dyn { model: m.dog_body, inst: Instance::new(base * Mat4::from_rotation_z((d.phase * 2.0).cos() * 0.05 * run), none), center, radius: 0.9 });
            for (k, (x, z)) in [(0.24f32, -0.08f32), (0.24, 0.08), (-0.26, -0.08), (-0.26, 0.08)].iter().enumerate() {
                let ph = d.phase + if k == 0 || k == 3 { 0.0 } else { std::f32::consts::PI };
                let a = ph.sin() * 0.75 * run;
                out.push(Dyn { model: m.dog_leg, inst: Instance::new(base * Mat4::from_translation(Vec3::new(*x, -0.04, *z)) * Mat4::from_rotation_z(a), none), center, radius: 0.9 });
            }
        }
    }
}

fn turn_to(yaw: f32, want: f32, max: f32) -> f32 {
    let mut d = (want - yaw).rem_euclid(std::f32::consts::TAU);
    if d > std::f32::consts::PI {
        d -= std::f32::consts::TAU;
    }
    yaw + d.clamp(-max, max)
}

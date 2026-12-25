//! Small rigid bodies: the cargo in the truck bed and everything the truck knocks apart
//! (fence pickets, firewood, barrels, signs, washing lines). Impulse-based contacts against the
//! terrain, the moving truck (bed, hull, wheels) and each other.
use crate::mesh::*;
use crate::render::{Instance, ModelDesc, Renderer};
use crate::scene::Dyn;
use crate::terrain::Terrain;
use crate::texgen::*;
use crate::util::*;
use crate::vehicle::Vehicle;

use crate::audio::{HIT_CRACK, HIT_HOLLOW, HIT_KNOCK, HIT_STONE, HIT_THUD};
use crate::world::{LooseKind, PropInst, PropKind, World};
use glam::{Mat3, Mat4, Quat, Vec2, Vec3};

// Truck bed interior in chassis coordinates.
const BED_X0: f32 = -3.91;
const BED_X1: f32 = -1.19;
const BED_HW: f32 = 1.18;
const BED_FLOOR: f32 = 1.0;
const BED_WALL: f32 = 1.62;
const BED_HEAD: f32 = 2.03;
const MAX_BODIES: usize = 1100;
const DT: f32 = 1.0 / 240.0;

/// Stations along the bed (chassis x) where the straps cross the load.
const STRAP_X: [f32; 3] = [-3.4, -2.6, -1.75];
const STRAP_N: usize = 30;

/// Points scattered over the surface of a body.
pub fn surface_points(shape: Shape, pos: Vec3, rot: Quat, out: &mut Vec<Vec3>) {
    match shape {
        Shape::Box(h) => {
            for i in 0..=6 {
                for j in 0..=6 {
                    for k in 0..=6 {
                        if i == 0 || i == 6 || j == 0 || j == 6 || k == 0 || k == 6 {
                            out.push(pos + rot * (Vec3::new(i as f32 / 3.0 - 1.0, j as f32 / 3.0 - 1.0, k as f32 / 3.0 - 1.0) * h));
                        }
                    }
                }
            }
        }
        Shape::Cyl(r, hl) => {
            for i in 0..=18 {
                let x = (i as f32 / 9.0 - 1.0) * hl;
                for k in 0..20 {
                    let a = k as f32 / 20.0 * std::f32::consts::TAU;
                    out.push(pos + rot * Vec3::new(x, a.cos() * r, a.sin() * r));
                }
            }
        }
    }
}

/// The line a taut strap takes across a load at station `x`: from one anchor, over whatever stands
/// highest, down to the other. Returned as (z, y) points evenly spaced along the strap; empty if
/// nothing is there to strap.
pub fn strap_line(points: &[Vec3], x: f32, z_anchor: f32, y_anchor: f32) -> Vec<Vec2> {
    let mut pts: Vec<Vec2> = points.iter().filter(|p| (p.x - x).abs() < 0.09 && p.z.abs() < z_anchor && p.y > y_anchor).map(|p| Vec2::new(p.z, p.y)).collect();
    if pts.is_empty() {
        return Vec::new();
    }
    pts.push(Vec2::new(-z_anchor, y_anchor));
    pts.push(Vec2::new(z_anchor, y_anchor));
    pts.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    // upper convex hull
    let mut hull: Vec<Vec2> = Vec::new();
    for p in pts {
        while hull.len() >= 2 {
            let (o, a) = (hull[hull.len() - 2], hull[hull.len() - 1]);
            if (a.x - o.x) * (p.y - o.y) - (a.y - o.y) * (p.x - o.x) >= 0.0 {
                hull.pop();
            } else {
                break;
            }
        }
        hull.push(p);
    }
    // resample by length
    let mut len = vec![0.0f32];
    for w in hull.windows(2) {
        len.push(len[len.len() - 1] + (w[1] - w[0]).length());
    }
    let total = *len.last().unwrap();
    let mut out = Vec::with_capacity(STRAP_N + 1);
    let mut k = 0;
    for i in 0..=STRAP_N {
        let d = total * i as f32 / STRAP_N as f32;
        while k + 2 < hull.len() && len[k + 1] < d {
            k += 1;
        }
        let f = if len[k + 1] > len[k] { ((d - len[k]) / (len[k + 1] - len[k])).clamp(0.0, 1.0) } else { 0.0 };
        out.push(hull[k].lerp(hull[k + 1], f));
    }
    out
}

/// Webbing straps with a ratchet each. The mesh always has the same layout, so a new set of lines
/// can be written straight over the old vertices.
pub fn strap_mesh(lines: &[(f32, Vec<Vec2>)], z_anchor: f32, y_anchor: f32) -> Mesh {
    let mut b = MeshBuilder::new();
    for (x, line) in lines {
        // nothing to hold: tuck the strap away under the floor
        let hidden: Vec<Vec2> = (0..=STRAP_N).map(|i| Vec2::new(-0.2 + 0.4 * i as f32 / STRAP_N as f32, y_anchor - 0.045)).collect();
        let l = if line.len() == STRAP_N + 1 { line } else { &hidden };
        let w = 0.028;
        b.mat(L_WHITE, M_DEFAULT, rgb(0.74, 0.44, 0.03), 0.82);
        for i in 0..STRAP_N {
            let (p, q) = (l[i], l[i + 1]);
            // the webbing lies just clear of what it crosses
            let (a0, a1) = (Vec3::new(x - w, p.y + 0.009, p.x), Vec3::new(x + w, p.y + 0.009, p.x));
            let (b0, b1) = (Vec3::new(x - w, q.y + 0.009, q.x), Vec3::new(x + w, q.y + 0.009, q.x));
            b.quad(a1, a0, b0, b1);
            let d = Vec3::new(0.0, 0.005, 0.0);
            b.quad(a0 - d, a1 - d, b1 - d, b0 - d);
        }
        // ratchet a little way up from one anchor, hooks at both ends
        let k = STRAP_N * 5 / 6;
        let (p, q) = (l[k], l[k + 1]);
        let ang = -(q.y - p.y).atan2(q.x - p.x);
        b.mat(L_WHITE, M_METAL, rgb(0.5, 0.5, 0.5), 0.4);
        b.with(translate(*x, p.y + 0.02, p.x) * Mat4::from_rotation_x(ang), |b| {
            b.rbox(Vec3::ZERO, Vec3::new(0.036, 0.012, 0.05), 0.004);
            b.rbox(Vec3::new(0.0, 0.022, 0.03), Vec3::new(0.03, 0.006, 0.035), 0.003);
        });
        for e in [l[0], l[STRAP_N]] {
            b.rbox(Vec3::new(*x, e.y + 0.012, e.x), Vec3::new(0.02, 0.016, 0.012), 0.004);
        }
    }
    b.finish()
}

#[derive(Clone, Copy)]
pub enum Shape {
    /// half extents
    Box(Vec3),
    /// axis along local X: radius, half length
    Cyl(f32, f32),
}

pub struct Body {
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub ang: Vec3,
    inv_mass: f32,
    inv_inertia: Vec3,
    shape: Shape,
    model: usize,
    scale: Vec3,
    tint: [f32; 4],
    /// pose in chassis coordinates while strapped down
    attach: Option<(Vec3, Quat)>,
    pub cargo: bool,
    asleep: bool,
    still: f32,
    friction: f32,
    buoyancy: f32,
    /// what it sounds like when struck (audio::HIT_*)
    pub mat: u8,
}

pub struct DebrisModels {
    /// the three scanned dry branches
    pub twig: Vec<usize>,
    /// the scanned junk models, in the order of `world::JUNK`
    pub junk: Vec<usize>,
    log_birch: usize,
    log_spruce: usize,
    plank: usize,
    /// broken masonry: a concrete slab piece, a piece of brickwork, a lump of rubble, a sheet of tin
    chunk: [usize; 4],
    crate_box: usize,
    drum: usize,
    barrel: [usize; 2],
    cloth: usize,
    hay: usize,
    pole: usize,
    lamp: usize,
    bucket: usize,
    milk_can: usize,
    bench: usize,
    stool: usize,
    tyre: usize,
    sack: usize,
    barrow: usize,
    beehive: usize,
    doghouse: usize,
    cabbage: usize,
    pumpkin: usize,
    basin: usize,
    tractor: usize,
    car: [usize; 3],
    tarp: usize,
    straps: usize,
}

fn op(b: MeshBuilder) -> ModelDesc {
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}

/// Log of length 1 and radius 1 along X (scaled per body).
fn unit_log(layer: u8, tint: [u8; 4]) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(layer, M_DEFAULT, tint, 0.0);
    b.uv_scale = 1.0;
    // a real stem: it tapers towards the top end, is never quite round, and swells where branches grew
    let shape = |x: f32, a: f32| -> f32 {
        let knot = |kx: f32, ka: f32| -> f32 {
            let da = ((a - ka + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI).abs();
            (-((x - kx) / 0.035).powi(2) - (da / 0.5).powi(2)).exp() * 0.11
        };
        (1.0 - 0.1 * (x + 0.5)) * (1.0 + 0.03 * (a * 2.0 + x * 4.0).sin() + 0.02 * (a * 5.0 - x * 9.0).sin()) + knot(-0.22, 1.1) + knot(0.08, 3.9) + knot(0.33, 2.3)
    };
    const NX: usize = 14;
    const NA: usize = 20;
    let base = b.mesh.verts.len() as u32;
    for i in 0..=NX {
        let x = i as f32 / NX as f32 - 0.5;
        for k in 0..=NA {
            let a = k as f32 / NA as f32 * std::f32::consts::TAU;
            let r = shape(x, a);
            b.v(Vec3::new(x, a.sin() * r, a.cos() * r), Vec3::new(0.0, a.sin(), a.cos()), Vec2::new(a * 0.3, (x + 0.5) * 2.5));
        }
    }
    for i in 0..NX as u32 {
        for k in 0..NA as u32 {
            let v0 = base + i * (NA as u32 + 1) + k;
            b.quad_idx(v0, v0 + NA as u32 + 1, v0 + NA as u32 + 2, v0 + 1);
        }
    }
    b.mat(L_LOG_END, M_DEFAULT, rgb(0.9, 0.85, 0.75), 0.0);
    for (x, n) in [(-0.5f32, Vec3::NEG_X), (0.5, Vec3::X)] {
        let base = b.mesh.verts.len() as u32;
        b.v(Vec3::new(x, 0.0, 0.0), n, Vec2::new(0.5, 0.5));
        for i in 0..=NA {
            let a = i as f32 / NA as f32 * std::f32::consts::TAU;
            let r = shape(x, a);
            b.v(Vec3::new(x, a.sin() * r, a.cos() * r), n, Vec2::new(0.5 + a.cos() * 0.45, 0.5 + a.sin() * 0.45));
        }
        for i in 0..NA as u32 {
            if n.x > 0.0 {
                b.tri(base, base + 1 + i, base + 2 + i);
            } else {
                b.tri(base, base + 2 + i, base + 1 + i);
            }
        }
    }
    op(b)
}

fn unit_box(layer: u8, tint: [u8; 4], uv: f32) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(layer, M_DEFAULT, tint, 0.0);
    b.uv_scale = uv;
    b.boxx(Vec3::ZERO, Vec3::splat(0.5));
    op(b)
}

/// A unit block with its corners knocked off and its faces uneven: what a wall breaks into.
fn broken_block(layer: u8, tint: [u8; 4], uv: f32, seed: f32) -> ModelDesc {
    let mut b = MeshBuilder::new();
    b.mat(layer, M_DEFAULT, tint, 0.0);
    b.uv_scale = uv;
    b.rbox(Vec3::ZERO, Vec3::splat(0.5), 0.07);
    for v in &mut b.mesh.verts {
        let p = Vec3::from(v.pos);
        // each corner broken back by its own amount, the faces dished and humped
        let corner = (p.x.abs() * p.y.abs() * p.z.abs() * 8.0).powf(1.5);
        let h = ((p.x * 12.9 + p.y * 78.2 + p.z * 37.7 + seed).sin() * 43758.5).fract();
        let wob = Vec3::new((p.y * 5.0 + seed).sin(), (p.z * 4.0 + seed * 2.0).sin(), (p.x * 6.0 - seed).sin()) * 0.035;
        v.pos = (p * (1.0 - corner * (0.1 + 0.3 * h.abs())) + wob).into();
    }
    op(b)
}

/// What a thing is made of, for the way it breaks.
#[derive(Clone, Copy, PartialEq)]
pub enum Stuff {
    Wood,
    Concrete,
    Brick,
    Sheet,
}

/// Things that have no recipe of their own in `shatter` but still give way to a truck: what they are made
/// of, and the closing speed (m/s) at which they do. Slower than that, they stop it like any wall.
pub fn breakable(p: &PropInst) -> Option<(Stuff, f32)> {
    use crate::town::*;
    match p.kind {
        PropKind::FencePanel => Some((Stuff::Concrete, 3.0)),
        PropKind::BusStop => Some((Stuff::Concrete, 4.5)),
        PropKind::Well => Some((Stuff::Wood, 3.0)),
        PropKind::DryWall => Some((Stuff::Concrete, 2.6)),
        PropKind::SlabStack => Some((Stuff::Concrete, 4.0)),
        PropKind::Banya => Some((Stuff::Wood, 6.5)),
        PropKind::Town => match p.variant {
            v if (T_SIGN..T_SIGN + 4).contains(&v) => Some((Stuff::Sheet, 1.4)),
            T_BOARD | T_SANDBOX => Some((Stuff::Wood, 1.8)),
            T_SWING | T_CLOTHES | T_CARPET => Some((Stuff::Sheet, 2.0)),
            T_BINS => Some((Stuff::Sheet, 2.8)),
            T_URN => Some((Stuff::Concrete, 1.8)),
            T_KIOSK => Some((Stuff::Sheet, 4.0)),
            v if v == T_GARAGE + 2 => Some((Stuff::Sheet, 4.5)),
            v if (T_GARAGE..T_GARAGE + 2).contains(&v) => Some((Stuff::Brick, 5.5)),
            _ => None,
        },
        _ => None,
    }
}

/// What a building that does not fall is faced with: the rubble a hard knock brings off it.
pub fn facing(p: &PropInst) -> Option<Stuff> {
    use crate::town::*;
    match p.kind {
        PropKind::House | PropKind::Chapel | PropKind::Shed => Some(Stuff::Wood),
        PropKind::Garage | PropKind::WaterTower | PropKind::Cistern | PropKind::RoadSlab => Some(Stuff::Concrete),
        PropKind::Town => match p.variant {
            T_KHR | T_SUBST => Some(Stuff::Concrete),
            T_HOUSE_A | T_HOUSE_B | T_HOUSE_C | T_SHOP | T_BOILER | T_CHIMNEY => Some(Stuff::Brick),
            _ => None,
        },
        _ => None,
    }
}

impl DebrisModels {
    pub fn build(r: &mut Renderer) -> DebrisModels {
        let crate_box = {
            let mut b = MeshBuilder::new();
            b.mat(L_PLANKS, M_DEFAULT, rgb(0.62, 0.52, 0.36), 0.0);
            b.uv_scale = 1.6;
            b.rbox(Vec3::ZERO, Vec3::splat(0.5), 0.012);
            b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.42, 0.3), 0.0);
            for s in [-1.0f32, 1.0] {
                for x in [-0.42f32, 0.42] {
                    b.boxx(Vec3::new(x, 0.0, s * 0.505), Vec3::new(0.06, 0.5, 0.012));
                }
                b.boxx(Vec3::new(0.0, 0.42, s * 0.505), Vec3::new(0.5, 0.06, 0.012));
                b.boxx(Vec3::new(0.0, -0.42, s * 0.505), Vec3::new(0.5, 0.06, 0.012));
            }
            r.add_model(&op(b))
        };
        // drums and barrels: axis along X
        let lay = |m: &ModelDesc| -> ModelDesc {
            let mut b = MeshBuilder::new();
            b.append(&m.opaque, Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2) * Mat4::from_translation(Vec3::new(0.0, -0.43, 0.0)));
            op(b)
        };
        let drum_src = {
            let mut b = MeshBuilder::new();
            b.mat(L_RUST, M_DEFAULT, rgb(0.2, 0.3, 0.42), 0.0);
            b.lathe(&[(0.27, 0.0), (0.28, 0.02), (0.28, 0.28), (0.293, 0.3), (0.28, 0.32), (0.28, 0.56), (0.293, 0.58), (0.28, 0.6), (0.28, 0.84), (0.27, 0.86), (0.255, 0.86), (0.25, 0.83)], 28, false);
            // the ends are flat discs with their own mapping (a lathe would wind the texture into a whirl)
            b.cyl(Vec3::new(0.0, 0.004, 0.0), Vec3::new(0.0, 0.0, 0.0), 0.27, 0.27, 28, false, true);
            b.cyl(Vec3::new(0.0, 0.826, 0.0), Vec3::new(0.0, 0.83, 0.0), 0.25, 0.25, 28, false, true);
            b.mat(L_WHITE, M_METAL, rgb(0.3, 0.3, 0.3), 0.45);
            b.cyl(Vec3::new(0.14, 0.83, 0.05), Vec3::new(0.14, 0.85, 0.05), 0.035, 0.03, 10, false, true);
            b.cyl(Vec3::new(-0.16, 0.83, -0.04), Vec3::new(-0.16, 0.842, -0.04), 0.018, 0.018, 8, false, true);
            op(b)
        };
        let tarp = {
            let mut b = MeshBuilder::new();
            b.uv_scale = 0.8;
            for (k, g) in [0.85f32, 1.0, 0.92].iter().enumerate() {
                b.mat(L_CANVAS, M_DEFAULT, rgb(0.13 * g, 0.15 * g, 0.085 * g), 0.0);
                let f = k as f32;
                b.with(translate(0.01 * f, -0.064 + 0.064 * f, -0.008 * f) * Mat4::from_rotation_y(0.03 * f - 0.03), |b| b.rbox(Vec3::ZERO, Vec3::new(0.45 - 0.012 * f, 0.034, 0.32 - 0.01 * f), 0.03));
            }
            b.mat(L_WHITE, M_DEFAULT, rgb(0.5, 0.42, 0.26), 0.85);
            for x in [-0.24f32, 0.22] {
                let loop_: Vec<Vec3> = [(-0.104f32, -0.325f32), (0.104, -0.325), (0.108, 0.325), (-0.104, 0.325), (-0.104, -0.325)].iter().map(|p| Vec3::new(x, p.0, p.1)).collect();
                b.tube(&loop_, &|_| 0.008, 6, false);
            }
            r.add_model(&op(b))
        };
        // two ratchet straps arching over the load
        let straps = r.add_model(&ModelDesc { opaque: strap_mesh(&[(STRAP_X[0], Vec::new()), (STRAP_X[1], Vec::new()), (STRAP_X[2], Vec::new())], BED_HW - 0.03, BED_FLOOR + 0.01), cutout: Mesh::default() });
        // an armful of hay: a lumpy, rounded clump
        let hay = {
            let mut b = MeshBuilder::new();
            b.mat(L_HAY, M_DEFAULT, rgb(1.0, 0.95, 0.85), 0.0);
            b.uv_scale = 0.9;
            b.blob(Vec3::ZERO, Vec3::new(0.52, 0.44, 0.52), 9, |d| {
                // a heap: flat underneath, ragged everywhere else
                let rag = crate::util::fbm3(d * 2.6, 3, 771) * 0.3 + crate::util::fbm3(d * 7.0, 2, 773) * 0.08;
                rag - if d.y < -0.2 { (-d.y - 0.2) * 0.5 } else { 0.0 }
            });
            r.add_model(&op(b))
        };
        // things built upright round the Y axis and centred; bodies want their axis along X
        let yx = |b: MeshBuilder| -> ModelDesc {
            let src = b.finish();
            let mut o = MeshBuilder::new();
            o.append(&src, Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2));
            op(o)
        };
        let galv = rgb(0.56, 0.58, 0.6);
        let bucket = {
            let mut b = MeshBuilder::new();
            b.mat(L_WHITE, M_METAL, galv, 0.42);
            b.lathe(&[(0.0, -0.15), (0.11, -0.15), (0.15, 0.15), (0.158, 0.15), (0.158, 0.16), (0.14, 0.16), (0.103, -0.135), (0.0, -0.135)], 24, false);
            let arc: Vec<Vec3> = (0..=8).map(|k| {
                let a = k as f32 / 8.0 * std::f32::consts::PI;
                Vec3::new(a.cos() * 0.155, 0.13 + a.sin() * 0.03, a.sin() * 0.16)
            }).collect();
            b.tube(&arc, &|_| 0.006, 5, false);
            r.add_model(&yx(b))
        };
        let milk_can = {
            let mut b = MeshBuilder::new();
            b.mat(L_WHITE, M_METAL, rgb(0.62, 0.64, 0.66), 0.35);
            b.lathe(&[(0.0, -0.29), (0.15, -0.29), (0.165, -0.27), (0.165, 0.08), (0.12, 0.19), (0.092, 0.21), (0.092, 0.26), (0.115, 0.27), (0.115, 0.29), (0.0, 0.29)], 24, false);
            for z in [-1.0f32, 1.0] {
                b.rbox(Vec3::new(0.0, 0.1, z * 0.175), Vec3::new(0.012, 0.05, 0.02), 0.006);
            }
            r.add_model(&yx(b))
        };
        let bench = {
            let mut b = MeshBuilder::new();
            b.mat(L_PLANKS, M_DEFAULT, rgb(0.55, 0.5, 0.44), 0.0);
            b.uv_scale = 1.0;
            b.rbox(Vec3::new(0.0, 0.21, 0.0), Vec3::new(0.75, 0.025, 0.17), 0.008);
            for x in [-0.6f32, 0.6] {
                b.rbox(Vec3::new(x, -0.02, 0.0), Vec3::new(0.03, 0.21, 0.15), 0.006);
            }
            b.rbox(Vec3::new(0.0, 0.02, 0.0), Vec3::new(0.6, 0.035, 0.02), 0.005);
            r.add_model(&op(b))
        };
        let stool = {
            let mut b = MeshBuilder::new();
            b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.44, 0.36), 0.0);
            b.rbox(Vec3::new(0.0, 0.2, 0.0), Vec3::new(0.19, 0.02, 0.19), 0.008);
            for (x, z) in [(-0.15f32, -0.15f32), (0.15, -0.15), (-0.15, 0.15), (0.15, 0.15)] {
                b.rbox(Vec3::new(x, -0.02, z), Vec3::new(0.022, 0.2, 0.022), 0.004);
            }
            r.add_model(&op(b))
        };
        let tyre = {
            let mut b = MeshBuilder::new();
            b.mat(L_RUBBER, M_RUBBER, rgb(0.5, 0.5, 0.5), 0.0);
            b.lathe(&[(0.27, -0.1), (0.4, -0.13), (0.49, -0.1), (0.5, 0.0), (0.49, 0.1), (0.4, 0.13), (0.27, 0.1), (0.29, 0.0), (0.27, -0.1)], 32, false);
            r.add_model(&yx(b))
        };
        let sack = {
            let mut b = MeshBuilder::new();
            b.mat(L_CANVAS, M_DEFAULT, rgb(0.62, 0.55, 0.42), 0.0);
            b.uv_scale = 0.8;
            b.ellipsoid(Vec3::ZERO, Vec3::new(0.32, 0.17, 0.21), 12, 8, |p| (p.x * 5.0).sin() * (p.z * 7.0).cos() * 0.012);
            b.ellipsoid(Vec3::new(0.3, 0.02, 0.0), Vec3::new(0.07, 0.05, 0.05), 6, 5, |_| 0.0);
            r.add_model(&op(b))
        };
        let barrow = {
            let mut b = MeshBuilder::new();
            b.mat(L_RUST, M_DEFAULT, rgb(0.34, 0.42, 0.36), 0.0);
            b.uv_scale = 0.6;
            // tray: a shallow open box
            b.rbox(Vec3::new(0.05, 0.0, 0.0), Vec3::new(0.38, 0.015, 0.26), 0.006);
            for z in [-1.0f32, 1.0] {
                b.with(translate(0.05, 0.11, z * 0.27) * Mat4::from_rotation_x(-z * 0.25), |b| b.rbox(Vec3::ZERO, Vec3::new(0.4, 0.12, 0.012), 0.005));
            }
            b.with(translate(0.45, 0.1, 0.0) * Mat4::from_rotation_z(-0.35), |b| b.rbox(Vec3::ZERO, Vec3::new(0.012, 0.13, 0.25), 0.005));
            b.with(translate(-0.34, 0.1, 0.0) * Mat4::from_rotation_z(0.2), |b| b.rbox(Vec3::ZERO, Vec3::new(0.012, 0.12, 0.25), 0.005));
            b.mat(L_PLANKS, M_DEFAULT, rgb(0.45, 0.4, 0.34), 0.0);
            for z in [-0.2f32, 0.2] {
                b.rbox(Vec3::new(-0.05, -0.06, z), Vec3::new(0.55, 0.018, 0.018), 0.005);
                b.rbox(Vec3::new(-0.3, -0.18, z), Vec3::new(0.018, 0.12, 0.018), 0.004);
            }
            b.mat(L_RUBBER, M_RUBBER, rgb(0.45, 0.45, 0.45), 0.0);
            b.cyl(Vec3::new(0.46, -0.14, -0.05), Vec3::new(0.46, -0.14, 0.05), 0.16, 0.16, 12, true, true);
            r.add_model(&op(b))
        };
        let beehive = {
            let mut b = MeshBuilder::new();
            b.mat(L_PAINTED, M_DEFAULT, rgb(1.0, 1.0, 1.0), 0.0);
            b.uv_scale = 0.7;
            b.rbox(Vec3::new(0.0, -0.02, 0.0), Vec3::new(0.24, 0.24, 0.24), 0.008);
            b.mat(L_ROOF, M_DEFAULT, rgb(0.6, 0.6, 0.62), 0.0);
            b.rbox(Vec3::new(0.0, 0.255, 0.0), Vec3::new(0.28, 0.035, 0.28), 0.008);
            b.mat(L_PLANKS, M_DEFAULT, rgb(0.4, 0.36, 0.32), 0.0);
            for (x, z) in [(-0.2f32, -0.2f32), (0.2, -0.2), (-0.2, 0.2), (0.2, 0.2)] {
                b.boxx(Vec3::new(x, -0.29, z), Vec3::new(0.025, 0.03, 0.025));
            }
            b.mat(L_WHITE, M_DEFAULT, rgb(0.03, 0.03, 0.03), 0.9);
            b.boxx(Vec3::new(0.0, -0.2, 0.242), Vec3::new(0.08, 0.008, 0.002));
            r.add_model(&op(b))
        };
        let doghouse = {
            let mut b = MeshBuilder::new();
            b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.42, 0.33), 0.0);
            b.uv_scale = 1.0;
            b.rbox(Vec3::new(0.0, -0.12, 0.0), Vec3::new(0.42, 0.3, 0.52), 0.01);
            b.mat(L_ROOF, M_DEFAULT, rgb(0.5, 0.36, 0.3), 0.0);
            for sx in [-1.0f32, 1.0] {
                b.with(translate(sx * 0.23, 0.28, 0.0) * Mat4::from_rotation_z(-sx * 0.62), |b| b.rbox(Vec3::ZERO, Vec3::new(0.31, 0.02, 0.6), 0.006));
            }
            b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.02), 0.95);
            b.rbox(Vec3::new(0.0, -0.2, 0.522), Vec3::new(0.17, 0.2, 0.004), 0.002);
            r.add_model(&op(b))
        };
        let cabbage = {
            let mut b = MeshBuilder::new();
            b.mat(L_WHITE, M_DEFAULT, rgb(0.42, 0.62, 0.3), 0.75);
            b.ellipsoid(Vec3::ZERO, Vec3::new(0.13, 0.1, 0.13), 10, 8, |p| ((p.x * 9.0).sin() * (p.z * 8.0).sin() + (p.y * 6.0).cos()) * 0.008);
            b.mat(L_WHITE, M_DEFAULT, rgb(0.2, 0.42, 0.14), 0.8);
            for k in 0..5 {
                let a = k as f32 * 1.257;
                b.with(Mat4::from_rotation_y(a) * translate(0.13, -0.05, 0.0) * Mat4::from_rotation_z(0.9), |b| b.ellipsoid(Vec3::ZERO, Vec3::new(0.1, 0.012, 0.09), 6, 4, |_| 0.0));
            }
            r.add_model(&yx(b))
        };
        let pumpkin = {
            let mut b = MeshBuilder::new();
            b.mat(L_WHITE, M_DEFAULT, rgb(0.85, 0.42, 0.08), 0.6);
            b.ellipsoid(Vec3::ZERO, Vec3::new(0.2, 0.15, 0.2), 16, 9, |p| (p.z.atan2(p.x) * 9.0).cos().abs() * -0.012);
            b.mat(L_WHITE, M_DEFAULT, rgb(0.3, 0.3, 0.12), 0.8);
            b.cyl(Vec3::new(0.0, 0.13, 0.0), Vec3::new(0.02, 0.2, 0.0), 0.02, 0.014, 6, false, true);
            r.add_model(&yx(b))
        };
        let basin = {
            let mut b = MeshBuilder::new();
            b.mat(L_WHITE, M_PAINT, rgb(0.78, 0.82, 0.86), 0.3);
            b.lathe(&[(0.0, -0.09), (0.21, -0.09), (0.3, 0.08), (0.31, 0.09), (0.29, 0.09), (0.205, -0.075), (0.0, -0.075)], 28, false);
            r.add_model(&yx(b))
        };
        let pole = {
            let mut b = MeshBuilder::new();
            b.append(&crate::props::pole().opaque, Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2) * translate(0.0, -3.45, 0.0));
            r.add_model(&op(b))
        };
        let lamp = {
            let mut b = MeshBuilder::new();
            b.append(&crate::props2::lamp_post().opaque, Mat4::from_rotation_z(-std::f32::consts::FRAC_PI_2) * translate(0.0, -3.05, 0.0));
            r.add_model(&op(b))
        };
        DebrisModels {
            junk: Vec::new(),
            twig: Vec::new(),
            log_birch: r.add_model(&unit_log(L_BARK_BIRCH, rgb(0.95, 0.95, 0.95))),
            log_spruce: r.add_model(&unit_log(L_LOGS, rgb(0.8, 0.7, 0.58))),
            plank: r.add_model(&unit_box(L_PLANKS, rgb(0.62, 0.58, 0.54), 1.0)),
            chunk: [
                r.add_model(&broken_block(L_CONCRETE, rgb(0.62, 0.61, 0.58), 0.9, 3.0)),
                r.add_model(&broken_block(L_BRICK, rgb(0.8, 0.74, 0.7), 1.2, 9.0)),
                r.add_model(&{
                    let mut b = MeshBuilder::new();
                    b.mat(L_CONCRETE, M_DEFAULT, rgb(0.6, 0.58, 0.55), 0.0);
                    b.uv_scale = 1.3;
                    b.blob(Vec3::ZERO, Vec3::new(0.5, 0.38, 0.44), 3, |d| 0.22 * (d.x * 4.1 + 1.0).sin() * (d.y * 3.3).cos() + 0.14 * (d.z * 6.7 + d.x * 5.0).sin());
                    op(b)
                }),
                r.add_model(&unit_box(L_RUST, rgb(0.6, 0.6, 0.6), 1.2)),
            ],
            crate_box,
            drum: r.add_model(&lay(&drum_src)),
            barrel: [r.add_model(&lay(&crate::props::barrel(0))), r.add_model(&lay(&crate::props::barrel(1)))],
            cloth: r.add_model(&unit_box(L_CANVAS, rgb(1.0, 1.0, 1.0), 2.0)),
            hay,
            pole,
            lamp,
            bucket,
            milk_can,
            bench,
            stool,
            tyre,
            sack,
            barrow,
            beehive,
            doghouse,
            cabbage,
            pumpkin,
            basin,
            tractor: r.add_model(&crate::props2::tractor()),
            car: [0u8, 1, 2].map(|v| {
                let (body, glass) = crate::car_mesh::saloon(v);
                r.add_model_ex(&body, &glass).0
            }),
            tarp,
            straps,
        }
    }
}

pub struct Debris {
    pub bodies: Vec<Body>,
    acc: f32,
    pub strapped: bool,
    strap_verts: Vec<crate::mesh::Vertex>,
    strap_dirty: bool,
    rng: Rng,
    /// mass of heavy things (machines) the truck is shoving along this frame
    pub shove: f32,
    /// the loudest knocks this frame: strength and what was struck (for audio)
    pub knocks: Vec<(f32, u8, Vec3)>,
}

fn body(pos: Vec3, rot: Quat, shape: Shape, mass: f32, model: usize, scale: Vec3, tint: [f32; 4]) -> Body {
    let h = match shape {
        Shape::Box(h) => h,
        Shape::Cyl(r, l) => Vec3::new(l, r * 0.87, r * 0.87),
    };
    // solid box inertia
    let i = Vec3::new(h.y * h.y + h.z * h.z, h.x * h.x + h.z * h.z, h.x * h.x + h.y * h.y) * (mass / 3.0);
    Body { pos, rot, vel: Vec3::ZERO, ang: Vec3::ZERO, inv_mass: 1.0 / mass, inv_inertia: Vec3::new(1.0 / i.x.max(1e-4), 1.0 / i.y.max(1e-4), 1.0 / i.z.max(1e-4)), shape, model, scale, tint, attach: None, cargo: false, asleep: false, still: 0.0, friction: 0.6, buoyancy: 1.4, mat: HIT_KNOCK }
}

impl Debris {
    pub fn new(m: &DebrisModels, world: &World) -> Debris {
        let mut d = Debris { bodies: Vec::new(), acc: 0.0, strapped: true, strap_verts: Vec::new(), strap_dirty: false, rng: Rng::new(77), knocks: Vec::new(), shove: 0.0 };
        let white = [1.0, 1.0, 1.0, 0.0];
        // the load, in chassis coordinates: logs, a crate, a drum, a rolled tarp
        let mut add = |d: &mut Debris, mut b: Body| {
            b.attach = Some((b.pos, b.rot));
            b.cargo = true;
            d.bodies.push(b);
        };
        for (y, z, r, l) in [(1.17f32, -0.78f32, 0.16f32, 1.05f32), (1.16, -0.44, 0.15, 1.0), (1.15, -0.12, 0.14, 1.08), (1.43, -0.61, 0.15, 0.98), (1.41, -0.28, 0.14, 1.02)] {
            add(&mut d, body(Vec3::new(-2.82, y, z), Quat::IDENTITY, Shape::Cyl(r, l), 70.0, m.log_birch, Vec3::new(l * 2.0, r, r), white));
        }
        add(&mut d, body(Vec3::new(-1.66, 1.31, 0.66), Quat::from_rotation_y(0.1), Shape::Box(Vec3::new(0.42, 0.3, 0.36)), 35.0, m.crate_box, Vec3::new(0.84, 0.6, 0.72), white));
        add(&mut d, body(Vec3::new(-2.75, 1.44, 0.72), Quat::from_rotation_z(std::f32::consts::FRAC_PI_2), Shape::Cyl(0.28, 0.43), 28.0, m.drum, Vec3::ONE, white));
        add(&mut d, body(Vec3::new(-3.4, 1.11, 0.55), Quat::from_rotation_y(1.5), Shape::Box(Vec3::new(0.45, 0.1, 0.32)), 14.0, m.tarp, Vec3::ONE, white));
        d.bodies[6].mat = HIT_HOLLOW;
        d.bodies[7].mat = HIT_THUD;
        d.rebuild_straps();
        // everything lying about the village yards: it all starts at rest and wakes when disturbed
        let up = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
        let mut rng = Rng::new(4711);
        for l in &world.loose {
            let yaw = Quat::from_rotation_y(l.yaw);
            let g = rng.range(0.85, 1.1);
            let grey = [g, g, g, 0.0];
            // (shape, mass, model, scale, tint, standing on end?, sound, friction)
            let (shape, mass, model, scale, tint, stand, mat, fr) = match l.kind {
                LooseKind::Bucket => (Shape::Cyl(0.155, 0.155), 1.6, m.bucket, Vec3::ONE, grey, true, HIT_HOLLOW, 0.5),
                LooseKind::MilkCan => (Shape::Cyl(0.165, 0.29), 8.0, m.milk_can, Vec3::ONE, grey, true, HIT_HOLLOW, 0.5),
                LooseKind::Bench => (Shape::Box(Vec3::new(0.75, 0.235, 0.17)), 14.0, m.bench, Vec3::ONE, grey, false, HIT_KNOCK, 0.6),
                LooseKind::Stool => (Shape::Box(Vec3::new(0.19, 0.22, 0.19)), 3.0, m.stool, Vec3::ONE, grey, false, HIT_KNOCK, 0.6),
                LooseKind::Tyre => (Shape::Cyl(0.5, 0.13), 18.0, m.tyre, Vec3::ONE, grey, true, HIT_THUD, 0.8),
                LooseKind::Crate => (Shape::Box(Vec3::new(0.3, 0.25, 0.3)), 9.0, m.crate_box, Vec3::new(0.6, 0.5, 0.6), grey, false, HIT_KNOCK, 0.6),
                LooseKind::Barrel => (Shape::Cyl(0.3, 0.45), 22.0, m.barrel[l.variant as usize % 2], Vec3::ONE, white, true, HIT_HOLLOW, 0.5),
                LooseKind::Sack => (Shape::Box(Vec3::new(0.32, 0.17, 0.21)), 30.0, m.sack, Vec3::ONE, grey, false, HIT_THUD, 0.9),
                LooseKind::Wheelbarrow => (Shape::Box(Vec3::new(0.62, 0.3, 0.28)), 16.0, m.barrow, Vec3::ONE, grey, false, HIT_HOLLOW, 0.6),
                LooseKind::Beehive => {
                    let c = [[0.35, 0.5, 0.75, 0.0], [0.85, 0.75, 0.3, 0.0], [0.8, 0.82, 0.8, 0.0], [0.4, 0.62, 0.42, 0.0]][l.variant as usize % 4];
                    (Shape::Box(Vec3::new(0.28, 0.32, 0.28)), 20.0, m.beehive, Vec3::ONE, c, false, HIT_KNOCK, 0.6)
                }
                LooseKind::Doghouse => (Shape::Box(Vec3::new(0.45, 0.43, 0.56)), 35.0, m.doghouse, Vec3::ONE, grey, false, HIT_KNOCK, 0.7),
                LooseKind::Cabbage => (Shape::Cyl(0.13, 0.1), 1.5, m.cabbage, Vec3::splat(rng.range(0.8, 1.15)), grey, true, HIT_THUD, 0.7),
                LooseKind::Pumpkin => (Shape::Cyl(0.2, 0.15), 5.0, m.pumpkin, Vec3::splat(rng.range(0.75, 1.2)), grey, true, HIT_THUD, 0.7),
                LooseKind::Log => {
                    let (r, hl) = (rng.range(0.085, 0.12), rng.range(0.22, 0.27));
                    (Shape::Cyl(r, hl), 9.0, if l.variant % 2 == 0 { m.log_birch } else { m.log_spruce }, Vec3::new(hl * 2.0, r, r), grey, false, HIT_KNOCK, 0.6)
                }
                LooseKind::Basin => (Shape::Cyl(0.3, 0.09), 2.0, m.basin, Vec3::ONE, white, true, HIT_HOLLOW, 0.5),
                LooseKind::Tractor => (Shape::Box(Vec3::new(1.75, 1.05, 0.9)), 2800.0, m.tractor, Vec3::ONE, white, false, crate::audio::HIT_METAL, 0.9),
                LooseKind::Car => (Shape::Box(Vec3::new(2.0, 0.7, 0.8)), 1000.0, m.car[l.variant as usize % 3], Vec3::ONE, white, false, crate::audio::HIT_METAL, 0.85),
            };
            // scaled models scale their shape with them
            let k = if matches!(l.kind, LooseKind::Cabbage | LooseKind::Pumpkin) { scale.x } else { 1.0 };
            let shape = match shape {
                Shape::Cyl(r, h) => Shape::Cyl(r * k, h * k),
                s => s,
            };
            let rest = match shape {
                Shape::Box(h) => h.y,
                Shape::Cyl(r, hl) => if stand { hl } else { r },
            };
            let mut rot = if stand { yaw * up } else { yaw };
            let mut pos = l.pos + Vec3::Y * (rest + 0.005);
            // big things stand square on the slope they are parked on, not level with one end in the air
            if let Shape::Box(h) = shape {
                if h.x.max(h.z) > 0.4 {
                    let e = h.x.max(h.z);
                    let (x, z) = (l.pos.x, l.pos.z);
                    let gx = (world.base_h(x + e, z) - world.base_h(x - e, z)) / (2.0 * e);
                    let gz = (world.base_h(x, z + e) - world.base_h(x, z - e)) / (2.0 * e);
                    let n = Vec3::new(-gx, 1.0, -gz).normalize();
                    rot = Quat::from_rotation_arc(Vec3::Y, n) * rot;
                    let mid = (world.base_h(x + e, z) + world.base_h(x - e, z) + world.base_h(x, z + e) + world.base_h(x, z - e)) * 0.25;
                    pos = Vec3::new(x, mid, z) + n * (rest + 0.01);
                }
            }
            let mut b = body(pos, rot, shape, mass, model, scale, tint);
            b.mat = mat;
            b.friction = fr;
            b.asleep = true;
            d.bodies.push(b);
        }
        d
    }

    /// Mission cargo: a load of saw logs dropped into the bed, unstrapped.
    pub fn load_logs(&mut self, m: &DebrisModels, veh: &Vehicle, n: usize) {
        for b in self.bodies.iter_mut() {
            b.cargo = false;
            b.attach = None;
        }
        self.strapped = false;
        for k in 0..n {
            let (row, col) = (k / 4, k % 4);
            let z = if row == 0 { -0.6 + col as f32 * 0.4 } else { -0.4 + col as f32 * 0.4 };
            let (r, hl) = (0.165 + 0.012 * (k % 3) as f32, 1.22);
            let local = Vec3::new(-2.55 + 0.04 * (k % 2) as f32, BED_FLOOR + 0.25 + row as f32 * 0.36 + k as f32 * 0.04, z);
            let mut b = body(veh.chassis_point(local), veh.rot, Shape::Cyl(r, hl), 120.0, m.log_spruce, Vec3::new(hl * 2.0, r, r), [1.0, 1.0, 1.0, 0.0]);
            b.cargo = true;
            b.vel = veh.vel;
            self.bodies.push(b);
        }
    }

    /// Hand over whatever cargo is still in the bed. Returns (delivered, loaded).
    pub fn deliver(&mut self, veh: &Vehicle) -> (usize, usize) {
        let total = self.bodies.iter().filter(|b| b.cargo).count();
        let inv = veh.rot.inverse();
        let in_bed = |b: &Body| {
            let l = inv * (b.pos - veh.pos) + crate::vehicle::sp().com;
            b.cargo && (b.attach.is_some() || (l.x > BED_X0 - 0.1 && l.x < BED_X1 + 0.1 && l.z.abs() < BED_HW + 0.1 && l.y > BED_FLOOR - 0.2 && l.y < BED_HEAD + 1.0))
        };
        let n = self.bodies.iter().filter(|b| in_bed(b)).count();
        self.bodies.retain(|b| !in_bed(b));
        // what fell off on the way stays where it lies
        for b in self.bodies.iter_mut() {
            b.cargo = false;
        }
        self.strapped = false;
        (n, total)
    }

    /// Solid things lying on the ground near the truck that a wheel would have to climb over:
    /// capsules given as (end, end, radius).
    pub fn obstacles(&self, veh: &Vehicle, out: &mut Vec<(Vec3, Vec3, f32)>) {
        out.clear();
        let inv = veh.rot.inverse();
        for b in &self.bodies {
            if b.attach.is_some() || b.inv_mass > 0.2 || (b.pos - veh.pos).length_squared() > 49.0 || b.vel.length_squared() > 4.0 {
                continue;
            }
            // nothing that is riding in the bed
            let l = inv * (b.pos - veh.pos) + crate::vehicle::sp().com;
            if l.x > BED_X0 - 0.2 && l.x < BED_X1 + 0.2 && l.z.abs() < BED_HW + 0.2 && l.y > BED_FLOOR - 0.2 {
                continue;
            }
            // only logs and poles lying down: low enough to climb, heavy enough to stay put under a
            // tyre. Anything boxy or upright is simply shoved aside by the hull instead.
            let (axis, half, r) = match b.shape {
                Shape::Cyl(r, hl) => (b.rot * Vec3::X, hl, r),
                Shape::Box(_) => continue,
            };
            if r < 0.06 || r > 0.17 || axis.y.abs() > 0.45 || out.len() >= 24 {
                continue;
            }
            out.push((b.pos - axis * half, b.pos + axis * half, r));
        }
    }

    pub fn cargo_aboard(&self) -> usize {
        self.bodies.iter().filter(|b| b.cargo && b.attach.is_some()).count()
    }

    /// How many pieces of cargo are physically in the bed right now.
    pub fn cargo_in_bed(&self, veh: &Vehicle) -> usize {
        let inv = veh.rot.inverse();
        self.bodies.iter().filter(|b| {
            let l = inv * (b.pos - veh.pos) + crate::vehicle::sp().com;
            b.cargo && l.x > BED_X0 - 0.1 && l.x < BED_X1 + 0.1 && l.z.abs() < BED_HW + 0.1 && l.y > BED_FLOOR - 0.2 && l.y < BED_HEAD + 1.0
        }).count()
    }

    /// Strap down whatever currently lies in the bed, or release the straps.
    pub fn toggle_straps(&mut self, veh: &Vehicle) -> bool {
        self.strapped = !self.strapped;
        let inv = veh.rot.inverse();
        let relay = self.strapped;
        for b in &mut self.bodies {
            if self.strapped {
                let local = inv * (b.pos - veh.pos) + crate::vehicle::sp().com;
                if local.x > BED_X0 && local.x < BED_X1 && local.z.abs() < BED_HW && local.y > BED_FLOOR - 0.1 && local.y < BED_HEAD + 0.3 {
                    b.attach = Some((local, (inv * b.rot).normalize()));
                }
            } else if let Some((lp, lr)) = b.attach.take() {
                b.pos = veh.chassis_point(lp);
                b.rot = (veh.rot * lr).normalize();
                b.vel = veh.vel + veh.ang.cross(b.pos - veh.pos);
                b.ang = veh.ang;
                b.asleep = false;
                b.still = 0.0;
            }
        }
        if relay {
            self.rebuild_straps();
        }
        self.strapped
    }

    fn push(&mut self, b: Body) {
        if self.bodies.len() >= MAX_BODIES {
            // recycle the oldest piece of rubble that has come to rest
            if let Some(i) = self.bodies.iter().position(|b| !b.cargo && b.asleep) {
                self.bodies.remove(i);
            } else {
                return;
            }
        }
        self.bodies.push(b);
    }

    /// Turn a static prop into loose parts. `push` is the velocity of whatever hit it.
    /// One piece of `stuff`, `size` across, as a body.
    fn piece(&mut self, m: &DebrisModels, stuff: Stuff, pos: Vec3, rot: Quat, size: Vec3, lump: bool) -> Body {
        let vol = size.x * size.y * size.z;
        let g = self.rng.range(0.82, 1.1);
        let (model, mass, tint, mat) = match stuff {
            Stuff::Wood => (m.plank, (vol * 550.0).clamp(0.6, 90.0), [g, g * 0.97, g * 0.92, 0.0], HIT_KNOCK),
            Stuff::Concrete => (if lump { m.chunk[2] } else { m.chunk[0] }, (vol * 2300.0).clamp(1.5, 600.0), [g, g, g * 0.98, 0.0], HIT_STONE),
            Stuff::Brick => (if lump { m.chunk[2] } else { m.chunk[1] }, (vol * 1800.0).clamp(1.5, 500.0), if lump { [g * 1.25, g * 0.7, g * 0.55, 0.0] } else { [g, g, g, 0.0] }, HIT_STONE),
            Stuff::Sheet => (m.chunk[3], (vol * 7800.0).clamp(0.8, 60.0), [g * 0.8, g * 0.82, g * 0.85, 0.0], HIT_HOLLOW),
        };
        let mut b = body(pos, rot, Shape::Box(size * 0.5), mass, model, size, tint);
        b.mat = mat;
        b.friction = 0.8;
        b
    }

    /// A thing with no recipe of its own comes apart into pieces of its own bulk: a wall into slabs, a
    /// hollow box into the panels of its shell, a post into lengths; and a scatter of small rubble.
    pub fn shatter_box(&mut self, m: &DebrisModels, center: Vec3, half: Vec3, yaw: f32, push: Vec3, stuff: Stuff, veh: &Vehicle) {
        let rot = Quat::from_rotation_y(yaw);
        let cnt = |h: f32| -> usize { if h < 0.13 { 1 } else { ((2.0 * h / 0.6).round() as usize).clamp(1, 5) } };
        let (nx, ny, nz) = (cnt(half.x), cnt(half.y), cnt(half.z));
        let hollow = half.x > 0.55 && half.y > 0.55 && half.z > 0.55;
        let wall = match stuff {
            Stuff::Sheet => 0.012,
            Stuff::Wood => 0.035,
            Stuff::Concrete => 0.1,
            Stuff::Brick => 0.14,
        };
        let cell = Vec3::new(2.0 * half.x / nx as f32, 2.0 * half.y / ny as f32, 2.0 * half.z / nz as f32);
        let mut parts: Vec<Body> = Vec::new();
        for i in 0..nx {
            for j in 0..ny {
                for k in 0..nz {
                    let (ex, ez, top) = (i == 0 || i + 1 == nx, k == 0 || k + 1 == nz, j + 1 == ny);
                    if hollow && !(ex || ez || top) {
                        continue;
                    }
                    let mut size = cell * Vec3::new(self.rng.range(0.72, 0.98), self.rng.range(0.72, 0.98), self.rng.range(0.72, 0.98));
                    // a solid thing of sheet or board is thin in its thinnest direction
                    if !hollow && matches!(stuff, Stuff::Sheet | Stuff::Wood) {
                        if size.x <= size.y && size.x <= size.z {
                            size.x = size.x.min(wall * 2.0);
                        } else if size.z <= size.y {
                            size.z = size.z.min(wall * 2.0);
                        } else {
                            size.y = size.y.min(wall * 2.0);
                        }
                    }
                    if hollow {
                        // panels of the shell: thin across the wall they come from
                        if top && !(ex || ez) {
                            size.y = wall;
                        } else if ex && (!ez || cell.x < cell.z) {
                            size.x = wall;
                        } else {
                            size.z = wall;
                        }
                    }
                    let l = Vec3::new(-half.x + (i as f32 + 0.5) * cell.x, -half.y + (j as f32 + 0.5) * cell.y, -half.z + (k as f32 + 0.5) * cell.z);
                    let tilt = Quat::from_euler(glam::EulerRot::XYZ, self.rng.sf() * 0.06, self.rng.sf() * 0.06, self.rng.sf() * 0.06);
                    let b = self.piece(m, stuff, center + rot * l, rot * tilt, size, false);
                    parts.push(b);
                    if parts.len() >= 46 {
                        break;
                    }
                }
            }
        }
        // what crumbles off where the pieces part
        if matches!(stuff, Stuff::Concrete | Stuff::Brick) {
            for _ in 0..(6 + (half.x * half.y * 6.0) as usize).min(16) {
                let l = Vec3::new(self.rng.sf() * half.x, self.rng.sf() * half.y, self.rng.sf() * half.z);
                let s = self.rng.range(0.07, 0.2);
                let q = Quat::from_euler(glam::EulerRot::XYZ, self.rng.sf() * 3.0, self.rng.sf() * 3.0, self.rng.sf() * 3.0);
                let size = Vec3::new(s, s * self.rng.range(0.5, 0.9), s * self.rng.range(0.6, 1.0));
                let b = self.piece(m, stuff, center + rot * l, q, size, true);
                parts.push(b);
            }
        }
        let inv = veh.rot.inverse();
        let sp = push.length();
        for mut b in parts {
            let l = inv * (b.pos - veh.pos);
            let side = (l.z.abs() - 1.35).max(0.0);
            let ahead = (l.x.abs() - 4.3).max(0.0);
            // pieces in the truck's path are thrown; the rest drop where they stood
            let k = (1.0 - smoothstep(0.0, 1.2, side)) * (1.0 - smoothstep(0.0, 2.0, ahead));
            let jitter = Vec3::new(self.rng.sf(), self.rng.f() * 1.3, self.rng.sf());
            b.vel = push * self.rng.range(0.35, 0.8) * k + jitter * (0.3 + sp * 0.14 * (0.3 + 0.7 * k));
            b.ang = Vec3::new(self.rng.sf(), self.rng.sf(), self.rng.sf()) * (0.4 + sp * 0.45 * (0.2 + 0.8 * k));
            self.push(b);
        }
    }

    /// A hard knock on a wall that stands: chips and lumps of its facing fly off and lie where they fall.
    pub fn rubble(&mut self, m: &DebrisModels, point: Vec3, normal: Vec3, speed: f32, stuff: Stuff) {
        let n = ((speed * 2.2) as usize).clamp(4, 14);
        for _ in 0..n {
            let s = self.rng.range(0.05, 0.19) * (0.7 + speed * 0.05).min(1.4);
            let size = match stuff {
                Stuff::Wood => Vec3::new(s * self.rng.range(2.0, 5.0), s * 0.45, s * 0.2),
                Stuff::Sheet => Vec3::new(s * 2.0, s * 1.4, 0.008),
                _ => Vec3::new(s, s * self.rng.range(0.5, 0.9), s * self.rng.range(0.6, 1.0)),
            };
            let q = Quat::from_euler(glam::EulerRot::XYZ, self.rng.sf() * 3.0, self.rng.sf() * 3.0, self.rng.sf() * 3.0);
            let side = Vec3::new(self.rng.sf(), self.rng.sf() * 0.6, self.rng.sf());
            let mut b = self.piece(m, stuff, point + normal * 0.12 + side * 0.45, q, size, true);
            b.vel = normal * self.rng.range(0.8, 2.6) * (0.5 + speed * 0.16) + Vec3::Y * self.rng.range(0.4, 2.8) + side * 1.4;
            b.ang = Vec3::new(self.rng.sf(), self.rng.sf(), self.rng.sf()) * 7.0;
            self.push(b);
        }
    }

    pub fn shatter(&mut self, m: &DebrisModels, p: &PropInst, push: Vec3, veh: &Vehicle) {
        let base = Mat4::from_rotation_translation(Quat::from_rotation_y(p.yaw), p.pos);
        let rot = Quat::from_rotation_y(p.yaw);
        let white = [1.0, 1.0, 1.0, 0.0];
        let mut parts: Vec<Body> = Vec::new();
        match p.kind {
            PropKind::Fence => {
                let tint = [[0.62, 0.58, 0.54, 0.0], [0.5, 0.47, 0.44, 0.0], [0.7, 0.66, 0.6, 0.0]][p.variant as usize % 3];
                let t = [tint[0] / 0.62, tint[1] / 0.58, tint[2] / 0.54, 0.0];
                for k in 0..15 {
                    let x = -1.5 + 0.1 + k as f32 * 2.9 / 15.0;
                    parts.push(body(base.transform_point3(Vec3::new(x, 0.62, 0.0)), rot, Shape::Box(Vec3::new(0.04, 0.56, 0.012)), 1.6, m.plank, Vec3::new(0.08, 1.12, 0.022), t));
                }
                for y in [0.38f32, 0.98] {
                    parts.push(body(base.transform_point3(Vec3::new(0.0, y, -0.03)), rot, Shape::Box(Vec3::new(1.5, 0.045, 0.022)), 5.0, m.plank, Vec3::new(3.0, 0.09, 0.044), t));
                }
                parts.push(body(base.transform_point3(Vec3::new(-1.5, 0.5, -0.05)), rot, Shape::Box(Vec3::new(0.055, 0.85, 0.055)), 9.0, m.plank, Vec3::new(0.11, 1.7, 0.11), t));
            }
            PropKind::WoodPile => {
                let mut rng = Rng::new(70 + p.variant as u64);
                for row in 0..6 {
                    let n = 9 - (row / 2);
                    for k in 0..n {
                        let r = rng.range(0.085, 0.12);
                        let x = (k as f32 - (n as f32 - 1.0) * 0.5) * 0.225 + if row % 2 == 1 { 0.11 } else { 0.0 };
                        let y = 0.1 + row as f32 * 0.19;
                        let l = rng.range(0.42, 0.5);
                        let g = rng.range(0.75, 1.1);
                        let birch = rng.chance(0.5);
                        // logs lie along the pile's local z
                        let q = rot * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2);
                        parts.push(body(base.transform_point3(Vec3::new(x, y, 0.0)), q, Shape::Cyl(r, l), 9.0, if birch { m.log_birch } else { m.log_spruce }, Vec3::new(l * 2.0, r, r), [g, g, g, 0.0]));
                    }
                }
            }
            PropKind::Barrel => {
                let q = rot * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
                parts.push(body(p.pos + Vec3::Y * 0.45, q, Shape::Cyl(0.3, 0.45), 22.0, m.barrel[p.variant as usize % 2], Vec3::ONE, white));
            }
            PropKind::HayStack => {
                // the stack slumps into armfuls of hay
                let mut rng = Rng::new(90 + p.variant as u64);
                for ring in 0..4 {
                    let y = 0.3 + ring as f32 * 0.5;
                    let rad = 1.35 * (1.0 - (ring as f32 / 4.6).powi(2));
                    let n = (3.0 + rad * 4.5) as usize;
                    for k in 0..n {
                        let a = k as f32 / n as f32 * 6.283 + ring as f32 * 0.7;
                        let rr = rad * rng.range(0.55, 1.0);
                        let sz = Vec3::new(rng.range(0.55, 0.8), rng.range(0.38, 0.52), rng.range(0.5, 0.72));
                        let g = rng.range(0.85, 1.12);
                        let mut b = body(base.transform_point3(Vec3::new(a.cos() * rr, y, a.sin() * rr)), rot * Quat::from_rotation_y(rng.range(0.0, 6.28)), Shape::Box(sz * 0.42), 5.0, m.hay, sz, [g, g, g * 0.95, 0.0]);
                        b.friction = 0.95;
                        b.buoyancy = 2.2;
                        parts.push(b);
                    }
                }
            }
            PropKind::Shed => {
                // plank walls, a tin roof, and whatever was kept inside
                let tint = [[1.0, 1.0, 1.0, 0.0], [0.8, 0.78, 0.74, 0.0], [1.12, 1.1, 1.04, 0.0]][p.variant as usize % 3];
                let (hx, hz) = (2.5f32, 1.9f32);
                for s in [-1.0f32, 1.0] {
                    for k in 0..9 {
                        let x = -hx + 0.28 + k as f32 * (2.0 * hx - 0.56) / 8.0;
                        let hh = if s > 0.0 { 1.35 } else { 1.05 };
                        parts.push(body(base.transform_point3(Vec3::new(x, hh, s * hz)), rot, Shape::Box(Vec3::new(0.27, hh, 0.014)), 7.0, m.plank, Vec3::new(0.54, hh * 2.0, 0.028), tint));
                    }
                    for k in 0..6 {
                        let z = -hz + 0.3 + k as f32 * (2.0 * hz - 0.6) / 5.0;
                        parts.push(body(base.transform_point3(Vec3::new(s * hx, 1.15, z)), rot, Shape::Box(Vec3::new(0.014, 1.15, 0.29)), 7.0, m.plank, Vec3::new(0.028, 2.3, 0.58), tint));
                    }
                }
                for k in 0..4 {
                    let x = -1.95 + k as f32 * 1.3;
                    let mut b = body(base.transform_point3(Vec3::new(x, 2.65, 0.0)), rot * Quat::from_rotation_x(0.15), Shape::Box(Vec3::new(0.64, 0.012, 2.2)), 9.0, m.cloth, Vec3::new(1.28, 0.024, 4.4), [0.42, 0.44, 0.47, 0.0]);
                    b.mat = HIT_HOLLOW;
                    parts.push(b);
                }
                for (k, (dx, dz)) in [(-1.4f32, -0.9f32), (-0.4, 0.8), (0.9, -0.6), (1.5, 0.7)].iter().enumerate() {
                    let c = base.transform_point3(Vec3::new(*dx, 0.3, *dz));
                    parts.push(if k % 2 == 0 {
                        body(c, rot, Shape::Box(Vec3::new(0.3, 0.25, 0.3)), 9.0, m.crate_box, Vec3::new(0.6, 0.5, 0.6), white)
                    } else {
                        body(c, rot, Shape::Box(Vec3::new(0.32, 0.17, 0.21)), 30.0, m.sack, Vec3::ONE, white)
                    });
                }
            }
            PropKind::Greenhouse => {
                // hoops, torn film, the base boards
                for k in 0..7 {
                    let z = -3.0 + k as f32;
                    for s in [-1.0f32, 1.0] {
                        parts.push(body(base.transform_point3(Vec3::new(s * 1.1, 1.2, z)), rot * Quat::from_rotation_z(s * 0.5), Shape::Box(Vec3::new(0.025, 1.25, 0.025)), 2.5, m.plank, Vec3::new(0.05, 2.5, 0.05), white));
                    }
                }
                for k in 0..4 {
                    let z = -2.25 + k as f32 * 1.5;
                    for s in [-1.0f32, 1.0] {
                        let mut b = body(base.transform_point3(Vec3::new(s * 0.95, 1.4, z)), rot * Quat::from_rotation_z(s * 0.6), Shape::Box(Vec3::new(0.008, 1.0, 0.72)), 0.8, m.cloth, Vec3::new(0.016, 2.0, 1.44), [0.8, 0.86, 0.82, 0.0]);
                        b.friction = 0.9;
                        b.mat = HIT_THUD;
                        parts.push(b);
                    }
                }
                for s in [-1.0f32, 1.0] {
                    parts.push(body(base.transform_point3(Vec3::new(s * 1.5, 0.1, 0.0)), rot, Shape::Box(Vec3::new(0.03, 0.12, 3.0)), 8.0, m.plank, Vec3::new(0.06, 0.24, 6.0), white));
                }
            }
            PropKind::Pole => {
                // the scanned pole, snapped off at the foot
                let h = crate::scan::half("pole_1") * 1.15;
                let which = (((p.pos.x * 12.9898 + p.pos.z * 78.233).sin() * 43758.547).fract().abs() * 3.0) as usize % 3;
                parts.push(body(p.pos + Vec3::Y * (h.y - 0.25), rot * Quat::from_rotation_y(std::f32::consts::FRAC_PI_2), Shape::Box(Vec3::new(0.12, h.y, 0.12)), 190.0, m.junk[which], Vec3::splat(1.15), white));
            }
            PropKind::Twig => {
                // a dry branch: light, and it goes where the wheel sends it
                let which = (((p.pos.x * 12.9898 + p.pos.z * 78.233).sin() * 43758.547).fract().abs() * 3.0) as usize % 3;
                let h = crate::scan::half(["branch_1", "branch_2", "branch_3"][which]) * p.scale.x;
                parts.push(body(p.pos + Vec3::Y * h.y, rot, Shape::Box(Vec3::new(h.x.max(0.05), h.y.max(0.04), h.z)), 2.5, m.twig[which], p.scale, white));
            }
            PropKind::Junk => {
                // loose things simply come loose: the same object, now a body of its own
                let j = crate::world::JUNK[p.variant as usize];
                let h = crate::scan::half(j.0) * p.scale.x;
                parts.push(body(p.pos, rot * crate::world::junk_pose(p.scale.y), Shape::Box(h.max(Vec3::splat(0.04))), j.2.max(2.0), m.junk[p.variant as usize], Vec3::splat(p.scale.x), white));
            }
            PropKind::LampPost => {
                let q = rot * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
                parts.push(body(p.pos + Vec3::Y * 3.05, q, Shape::Cyl(0.12, 3.45), 320.0, m.lamp, Vec3::ONE, white));
            }
            PropKind::Sign => {
                parts.push(body(base.transform_point3(Vec3::new(0.0, 0.9, 0.0)), rot, Shape::Box(Vec3::new(0.045, 1.2, 0.045)), 8.0, m.plank, Vec3::new(0.09, 2.4, 0.09), white));
                parts.push(body(base.transform_point3(Vec3::new(0.0, 1.75, 0.06)), rot, Shape::Box(Vec3::new(0.62, 0.17, 0.018)), 4.0, m.plank, Vec3::new(1.24, 0.34, 0.036), [1.4, 1.4, 1.2, 0.0]));
            }
            PropKind::Laundry => {
                for x in [-2.4f32, 2.4] {
                    parts.push(body(base.transform_point3(Vec3::new(x, 0.85, 0.0)), rot, Shape::Box(Vec3::new(0.04, 1.15, 0.04)), 7.0, m.plank, Vec3::new(0.08, 2.3, 0.08), white));
                }
                for (cx, w, drop, col) in [(-1.75f32, 0.95f32, 1.05f32, [0.86f32, 0.86, 0.84]), (-0.8, 0.5, 0.62, [0.25, 0.4, 0.62]), (-0.2, 0.42, 0.7, [0.62, 0.14, 0.12]), (0.45, 0.6, 0.45, [0.85, 0.82, 0.7]), (1.15, 0.45, 0.75, [0.3, 0.45, 0.3]), (1.85, 0.7, 0.95, [0.9, 0.9, 0.88])] {
                    let mut b = body(base.transform_point3(Vec3::new(cx, 1.8 - drop * 0.5, 0.0)), rot, Shape::Box(Vec3::new(w * 0.5, drop * 0.5, 0.01)), 0.6, m.cloth, Vec3::new(w, drop, 0.012), [col[0], col[1], col[2], 0.0]);
                    b.friction = 0.9;
                    parts.push(b);
                }
            }
            _ => {}
        }
        let mat = match p.kind {
            PropKind::Barrel => HIT_HOLLOW,
            PropKind::HayStack | PropKind::Laundry => HIT_THUD,
            PropKind::LampPost => HIT_STONE,
            PropKind::Fence | PropKind::Sign | PropKind::Shed | PropKind::Greenhouse => HIT_CRACK,
            _ => HIT_KNOCK,
        };
        let inv = veh.rot.inverse();
        let sp = push.length();
        for mut b in parts {
            b.mat = if mat == HIT_CRACK { HIT_KNOCK } else { mat };
            // how squarely is this piece in the truck's way?
            let l = inv * (b.pos - veh.pos);
            let side = (l.z.abs() - 1.35).max(0.0);
            let ahead = (l.x.abs() - 4.3).max(0.0);
            let k = (1.0 - smoothstep(0.0, 0.9, side)) * (1.0 - smoothstep(0.0, 1.5, ahead));
            let jitter = Vec3::new(self.rng.sf(), self.rng.f() * 1.2, self.rng.sf());
            if p.kind == PropKind::Pole || p.kind == PropKind::LampPost {
                // snapped off at the foot: it topples the way it was pushed
                let dir = Vec3::new(push.x, 0.0, push.z).normalize_or_zero();
                b.vel = push * 0.35;
                b.ang = Vec3::Y.cross(dir) * (0.6 + sp * 0.12);
            } else {
                b.vel = push * self.rng.range(0.45, 0.85) * k + jitter * (0.35 + sp * 0.12 * k);
                b.ang = Vec3::new(self.rng.sf(), self.rng.sf(), self.rng.sf()) * (0.5 + sp * 0.5 * k);
            }
            self.push(b);
        }
    }

    pub fn update(&mut self, dt: f32, veh: &Vehicle, terrain: &Terrain) {
        self.knocks.clear();
        self.shove = 0.0;
        self.acc = (self.acc + dt).min(0.05);
        while self.acc >= DT {
            self.acc -= DT;
            self.step(veh, terrain);
        }
        // strapped cargo simply rides along
        for b in &mut self.bodies {
            if let Some((lp, lr)) = b.attach {
                b.pos = veh.chassis_point(lp);
                b.rot = (veh.rot * lr).normalize();
                b.vel = veh.vel + veh.ang.cross(b.pos - veh.pos);
                b.ang = veh.ang;
            }
        }
    }

    fn step(&mut self, veh: &Vehicle, terrain: &Terrain) {
        let vrot = Mat3::from_quat(veh.rot);
        let vinv = vrot.transpose();
        let to_local = |p: Vec3| -> Vec3 { vinv * (p - veh.pos) + crate::vehicle::sp().com };
        let truck_vel = |p: Vec3| -> Vec3 { veh.vel + veh.ang.cross(p - veh.pos) };
        let car = crate::vehicle::sp().ch.electric;
        let truck_moving = veh.vel.length() > 0.08 || veh.ang.length() > 0.05;
        let n = self.bodies.len();
        // ---- gather contacts and solve, body by body (static / kinematic surfaces)
        for bi in 0..n {
            let b = &mut self.bodies[bi];
            if b.attach.is_some() {
                continue;
            }
            let near = (b.pos - veh.pos).length() < 9.0;
            if b.asleep {
                if near && truck_moving {
                    b.asleep = false;
                    b.still = 0.0;
                } else {
                    continue;
                }
            }
            b.vel.y -= 9.81 * DT;
            let r = Mat3::from_quat(b.rot);
            let inv_i = r * Mat3::from_diagonal(b.inv_inertia) * r.transpose();
            // contact sample points on the body
            let mut pts: [Vec3; 8] = [Vec3::ZERO; 8];
            let mut np = 0;
            let local_c = to_local(b.pos);
            let in_bed = !car && local_c.x > BED_X0 - 0.05 && local_c.x < BED_X1 + 0.05 && local_c.z.abs() < BED_HW + 0.05 && local_c.y > BED_FLOOR - 0.15;
            // surface normal the body mostly rests on (for picking the lowest cylinder points)
            let rest_n = if in_bed { vrot.y_axis } else { Vec3::Y };
            match b.shape {
                Shape::Box(h) => {
                    for k in 0..8 {
                        let s = Vec3::new(if k & 1 == 0 { -1.0 } else { 1.0 }, if k & 2 == 0 { -1.0 } else { 1.0 }, if k & 4 == 0 { -1.0 } else { 1.0 });
                        pts[k] = b.pos + r * (h * s);
                    }
                    np = 8;
                }
                Shape::Cyl(rad, hl) => {
                    let a = r.x_axis;
                    let perp = rest_n - a * a.dot(rest_n);
                    if perp.length() > 0.25 {
                        // lying: the lowest point of each end circle (and the highest, for walls)
                        let d = perp.normalize();
                        let side = a.cross(d);
                        for (k, s) in [-1.0f32, 1.0].iter().enumerate() {
                            let c = b.pos + a * (hl * s);
                            pts[k * 4] = c - d * rad;
                            pts[k * 4 + 1] = c + d * rad;
                            pts[k * 4 + 2] = c + side * rad;
                            pts[k * 4 + 3] = c - side * rad;
                        }
                    } else {
                        // standing on its end: four points around each rim
                        let (u, v) = (r.y_axis, r.z_axis);
                        for (k, s) in [-1.0f32, 1.0].iter().enumerate() {
                            let c = b.pos + a * (hl * s);
                            pts[k * 4] = c + u * rad;
                            pts[k * 4 + 1] = c - u * rad;
                            pts[k * 4 + 2] = c + v * rad;
                            pts[k * 4 + 3] = c - v * rad;
                        }
                    }
                    np = 8;
                }
            }
            // contacts: (point, normal, penetration, surface velocity, friction)
            let mut cs: [(Vec3, Vec3, f32, Vec3, f32); 24] = [(Vec3::ZERO, Vec3::Y, 0.0, Vec3::ZERO, 0.0); 24];
            let mut nc = 0;
            let mut addc = |p: Vec3, nrm: Vec3, pen: f32, sv: Vec3, mu: f32, cs: &mut [(Vec3, Vec3, f32, Vec3, f32); 24], nc: &mut usize| {
                if *nc < 24 {
                    cs[*nc] = (p, nrm, pen, sv, mu);
                    *nc += 1;
                }
            };
            let gn = terrain.normal(b.pos.x, b.pos.z, 0.2);
            let mut hull_hit = false;
            for p in pts.iter().take(np) {
                let p = *p;
                let lp = to_local(p);
                if near && in_bed {
                    // inside the open box of the bed
                    if lp.y < BED_FLOOR {
                        addc(p, vrot.y_axis, BED_FLOOR - lp.y, truck_vel(p), 0.48, &mut cs, &mut nc);
                    }
                    if lp.y < BED_WALL {
                        if lp.z > BED_HW {
                            addc(p, -vrot.z_axis, lp.z - BED_HW, truck_vel(p), 0.4, &mut cs, &mut nc);
                        } else if lp.z < -BED_HW {
                            addc(p, vrot.z_axis, -BED_HW - lp.z, truck_vel(p), 0.4, &mut cs, &mut nc);
                        }
                        if lp.x < BED_X0 {
                            addc(p, vrot.x_axis, BED_X0 - lp.x, truck_vel(p), 0.4, &mut cs, &mut nc);
                        }
                    }
                    if lp.y < BED_HEAD && lp.x > BED_X1 {
                        addc(p, -vrot.x_axis, lp.x - BED_X1, truck_vel(p), 0.4, &mut cs, &mut nc);
                    }
                } else if near {
                    // the truck as a solid obstacle: cab + bonnet block and the bed block
                    let heavy = b.inv_mass < 0.002;
                    let [x0, x1, hw] = if car { crate::vehicle::sp().outline } else { [-4.0, 3.5, 1.29] };
                    let y0 = if car { -0.15 } else { 0.25 };
                    let top = if car { if lp.x > 0.9 { 0.72 } else { 1.22 } } else if lp.x < -0.3 { BED_WALL } else { 2.36 };
                    if lp.x > x0 && lp.x < x1 && lp.z.abs() < hw && lp.y > y0 && lp.y < top {
                        let d = [lp.x - x0, x1 - lp.x, lp.z + hw, hw - lp.z, top - lp.y, lp.y - y0];
                        let mut k = 0;
                        for i in 1..6 {
                            if d[i] < d[k] {
                                k = i;
                            }
                        }
                        let nl = [Vec3::NEG_X, Vec3::X, Vec3::NEG_Z, Vec3::Z, Vec3::Y, Vec3::NEG_Y][k];
                        addc(p, vrot * nl, d[k].min(0.25), truck_vel(p), 0.35, &mut cs, &mut nc);
                        if heavy {
                            hull_hit = true;
                        }
                    }
                    // wheels
                    for w in &veh.wheels {
                        let dv = p - w.hub;
                        let dist = dv.length();
                        if dist < crate::vehicle::sp().wheel_r && dist > 1e-3 {
                            addc(p, dv / dist, (crate::vehicle::sp().wheel_r - dist).min(0.2), truck_vel(p) + w.fwd * (w.omega * crate::vehicle::sp().wheel_r - truck_vel(w.hub).dot(w.fwd)) * 0.5, 0.8, &mut cs, &mut nc);
                        }
                    }
                }
                // ground
                let g = terrain.solid(p.x, p.z).0;
                if p.y < g {
                    addc(p, gn, (g - p.y).min(0.3), Vec3::ZERO, b.friction, &mut cs, &mut nc);
                }
                // water: buoyancy and drag per point
                let wl = terrain.world.water_level(p.x, p.z);
                if wl > g + 0.01 && p.y < wl {
                    let depth = (wl - p.y).min(0.3);
                    let flow = terrain.world.flow_at(p.x, p.z);
                    let rel = b.vel - Vec3::new(flow.x, 0.0, flow.y);
                    b.vel += (Vec3::Y * 9.81 * b.buoyancy * (depth / 0.3) - rel * 2.5) * (DT / np as f32);
                    b.ang *= 1.0 - 0.6 * DT / np as f32;
                }
            }
            // a big machine is wider than the gaps between its corners: test the truck's outline
            // against its box as well
            if near && b.inv_mass < 0.002 {
                if let Shape::Box(h) = b.shape {
                    let rt = r.transpose();
                    for x in [3.5f32, 2.0, 0.5, -1.5, -4.0] {
                        for z in [-1.27f32, -0.5, 0.5, 1.27] {
                            if z.abs() < 1.0 && x.abs() < 3.0 {
                                continue;
                            }
                            let p = veh.chassis_point(if car { Vec3::new(x * 0.65, 0.35, z * 0.74) } else { Vec3::new(x, 0.85, z) });
                            let l = rt * (p - b.pos);
                            if l.x.abs() < h.x && l.y.abs() < h.y && l.z.abs() < h.z {
                                // push the machine away through its nearest side face
                                let (dx, dz) = (h.x - l.x.abs(), h.z - l.z.abs());
                                let (nl, pen) = if dx < dz { (Vec3::new(-l.x.signum(), 0.0, 0.0), dx) } else { (Vec3::new(0.0, 0.0, -l.z.signum()), dz) };
                                addc(p, r * nl, pen.min(0.25), truck_vel(p), 0.3, &mut cs, &mut nc);
                                hull_hit = true;
                            }
                        }
                    }
                }
            }
            if hull_hit {
                self.shove += 1.0 / b.inv_mass;
            }
            // tree trunks keep rubble out
            let (bx, bz) = (b.pos.x, b.pos.z);
            let mut tree_push = Vec3::ZERO;
            terrain.world.cyls_near(bx, bz, |cy| {
                if cy.r <= 0.0 || b.pos.y > cy.top {
                    return;
                }
                let d = Vec3::new(bx - cy.x, 0.0, bz - cy.z);
                let dist = d.length();
                let pen = cy.r + 0.12 - dist;
                if pen > 0.0 && dist > 1e-3 {
                    tree_push += d / dist * pen;
                }
            });
            if tree_push != Vec3::ZERO {
                let nrm = tree_push.normalize();
                addc(b.pos, nrm, tree_push.length().min(0.2), Vec3::ZERO, 0.4, &mut cs, &mut nc);
            }
            // hard knocks bounce: remember how fast each contact was closing
            let mut rest = [0.0f32; 24];
            for (k, c) in cs.iter().take(nc).enumerate() {
                let vn0 = (b.vel + b.ang.cross(c.0 - b.pos) - c.3).dot(c.1);
                if vn0 < -1.2 {
                    rest[k] = -vn0 * 0.32;
                }
            }
            let mut body_knock = 0.0f32;
            // ---- sequential impulses
            for _ in 0..4 {
                for (ck, c) in cs.iter().take(nc).enumerate() {
                    let (p, nrm, pen, sv, mu) = *c;
                    let ra = p - b.pos;
                    let vrel = b.vel + b.ang.cross(ra) - sv;
                    let vn = vrel.dot(nrm);
                    let bias = ((pen - 0.005).max(0.0) * 0.2 / DT).min(1.8);
                    let k = b.inv_mass + nrm.dot((inv_i * ra.cross(nrm)).cross(ra));
                    let jn = ((-vn + bias.max(rest[ck])) / k).max(0.0);
                    if jn > 0.0 {
                        if vn < -1.2 {
                            body_knock = body_knock.max((-vn * 0.12).min(1.0));
                        }
                        let imp = nrm * jn;
                        b.vel += imp * b.inv_mass;
                        b.ang += inv_i * ra.cross(imp);
                        // friction
                        let vrel = b.vel + b.ang.cross(ra) - sv;
                        let vt = vrel - nrm * vrel.dot(nrm);
                        let vtl = vt.length();
                        if vtl > 1e-4 {
                            let t = vt / vtl;
                            let kt = b.inv_mass + t.dot((inv_i * ra.cross(t)).cross(ra));
                            let jt = (vtl / kt).min(mu * jn);
                            let imp = -t * jt;
                            b.vel += imp * b.inv_mass;
                            b.ang += inv_i * ra.cross(imp);
                        }
                    }
                }
            }
            if body_knock > 0.1 && self.knocks.len() < 32 {
                self.knocks.push((body_knock * (0.4 + (0.3 / b.inv_mass.max(0.02)).min(0.6)), b.mat, b.pos));
            }
            // integrate
            b.vel *= 1.0 - 0.05 * DT;
            b.ang *= 1.0 - 0.9 * DT;
            let sp = b.vel.length();
            if sp > 40.0 {
                b.vel *= 40.0 / sp;
            }
            b.pos += b.vel * DT;
            b.rot = (Quat::from_scaled_axis(b.ang * DT) * b.rot).normalize();
            // rest detection
            let moving = (b.vel - if in_bed && near { truck_vel(b.pos) } else { Vec3::ZERO }).length() > 0.12 || b.ang.length() > 0.5;
            if moving || nc == 0 {
                b.still = 0.0;
            } else {
                b.still += DT;
                if b.still > 1.2 && !(in_bed && truck_moving) {
                    b.asleep = true;
                    b.vel = if in_bed && near { truck_vel(b.pos) } else { Vec3::ZERO };
                    b.ang = Vec3::ZERO;
                }
            }
            if !b.pos.is_finite() || b.pos.y < -50.0 {
                b.pos = Vec3::new(veh.pos.x, veh.pos.y + 3.0, veh.pos.z);
                b.vel = Vec3::ZERO;
            }
        }
        // ---- body against body: bounding spheres strung along each body
        let mut pair_knocks: Vec<(f32, u8, Vec3)> = Vec::new();
        for i in 0..n {
            if self.bodies[i].attach.is_some() || self.bodies[i].asleep {
                continue;
            }
            for j in 0..n {
                if i == j {
                    continue;
                }
                let (a, b) = if i < j {
                    let (l, r) = self.bodies.split_at_mut(j);
                    (&mut l[i], &mut r[0])
                } else {
                    let (l, r) = self.bodies.split_at_mut(i);
                    (&mut r[0], &mut l[j])
                };
                // each awake pair once; awake-vs-resting pairs from the awake side
                if !b.asleep && b.attach.is_none() && j < i {
                    continue;
                }
                if (a.pos - b.pos).length_squared() > 9.0 {
                    continue;
                }
                let (sa, ra_) = proxies(a);
                let (sb, rb_) = proxies(b);
                let fixed_b = b.attach.is_some();
                let ia = inv_inertia_world(a);
                let ib = if fixed_b { Mat3::ZERO } else { inv_inertia_world(b) };
                let (ima, imb) = (a.inv_mass, if fixed_b { 0.0 } else { b.inv_mass });
                for pa in sa.iter() {
                    for pb in sb.iter() {
                        let d = *pa - *pb;
                        let dist = d.length();
                        let pen = ra_ + rb_ - dist;
                        if pen <= 0.0 || dist < 1e-4 {
                            continue;
                        }
                        let nrm = d / dist;
                        // contact point between the two spheres
                        let cp = *pb + nrm * (rb_ - pen * 0.5);
                        let (xa, xb) = (cp - a.pos, cp - b.pos);
                        let vrel = a.vel + a.ang.cross(xa) - b.vel - b.ang.cross(xb);
                        let vn = vrel.dot(nrm);
                        let bias = ((pen - 0.004).max(0.0) * 0.15 / DT).min(1.2);
                        let k = ima + imb + nrm.dot((ia * xa.cross(nrm)).cross(xa)) + nrm.dot((ib * xb.cross(nrm)).cross(xb));
                        let jn = ((-vn + bias) / k).max(0.0);
                        if jn <= 0.0 {
                            continue;
                        }
                        if vn < -1.5 && pair_knocks.len() < 16 {
                            pair_knocks.push(((-vn * 0.1).min(0.8), a.mat, a.pos));
                        }
                        let imp = nrm * jn;
                        a.vel += imp * ima;
                        a.ang += ia * xa.cross(imp);
                        if !fixed_b {
                            b.vel -= imp * imb;
                            b.ang -= ib * xb.cross(imp);
                            if jn > 0.02 && b.asleep {
                                b.asleep = false;
                                b.still = 0.0;
                            }
                        }
                        // friction between the two
                        let vrel = a.vel + a.ang.cross(xa) - b.vel - b.ang.cross(xb);
                        let vt = vrel - nrm * vrel.dot(nrm);
                        let vtl = vt.length();
                        if vtl > 1e-4 {
                            let t = vt / vtl;
                            let kt = ima + imb + t.dot((ia * xa.cross(t)).cross(xa)) + t.dot((ib * xb.cross(t)).cross(xb));
                            let jt = (vtl / kt).min(0.45 * jn);
                            a.vel -= t * jt * ima;
                            a.ang -= ia * xa.cross(t * jt);
                            if !fixed_b {
                                b.vel += t * jt * imb;
                                b.ang += ib * xb.cross(t * jt);
                            }
                        }
                    }
                }
            }
        }
        self.knocks.extend(pair_knocks);
    }

    /// Lay the straps over whatever is tied down (in chassis coordinates).
    fn rebuild_straps(&mut self) {
        let mut pts = Vec::new();
        for b in &self.bodies {
            if let Some((lp, lr)) = b.attach {
                surface_points(b.shape, lp, lr, &mut pts);
            }
        }
        let lines: Vec<(f32, Vec<Vec2>)> = STRAP_X.iter().map(|x| (*x, strap_line(&pts, *x, BED_HW - 0.03, BED_FLOOR + 0.01))).collect();
        self.strap_verts = strap_mesh(&lines, BED_HW - 0.03, BED_FLOOR + 0.01).verts;
        self.strap_dirty = true;
    }

    /// Send re-laid straps to the renderer.
    pub fn sync_straps(&mut self, r: &Renderer, m: &DebrisModels) {
        if self.strap_dirty {
            r.update_model_vertices(m.straps, &self.strap_verts);
            self.strap_dirty = false;
        }
    }

    /// Loose things that are moving: position, velocity and rough size (they make waves in water).
    pub fn movers(&self) -> impl Iterator<Item = (Vec3, Vec3, f32)> + '_ {
        self.bodies.iter().filter(|b| b.attach.is_none() && !b.asleep).map(|b| {
            let r = match b.shape {
                Shape::Box(h) => h.length(),
                Shape::Cyl(r, l) => (r * r + l * l).sqrt(),
            };
            (b.pos, b.vel, r)
        })
    }

    pub fn render(&self, m: &DebrisModels, veh: &Vehicle, out: &mut Vec<Dyn>) {
        for b in &self.bodies {
            let mat = Mat4::from_scale_rotation_translation(b.scale, b.rot, b.pos);
            out.push(Dyn { model: b.model, inst: Instance::new(mat, b.tint), center: b.pos, radius: 1.6 });
        }
        if self.strapped && self.cargo_aboard() > 0 {
            out.push(Dyn { model: m.straps, inst: Instance::new(veh.chassis_matrix(), [1.0, 1.0, 1.0, 0.0]), center: veh.pos, radius: 5.5 });
        }
    }
}

fn inv_inertia_world(b: &Body) -> Mat3 {
    let r = Mat3::from_quat(b.rot);
    r * Mat3::from_diagonal(b.inv_inertia) * r.transpose()
}

/// Spheres approximating a body for body-body contacts.
fn proxies(b: &Body) -> ([Vec3; 3], f32) {
    match b.shape {
        Shape::Cyl(r, hl) => {
            let a = b.rot * Vec3::X;
            let off = (hl - r).max(0.0);
            ([b.pos - a * off, b.pos, b.pos + a * off], r)
        }
        Shape::Box(h) => {
            // spheres along the longest axis, sized by the middle extent
            let (ax, long, r) = if h.x >= h.y && h.x >= h.z {
                (Vec3::X, h.x, h.y.max(h.z))
            } else if h.y >= h.z {
                (Vec3::Y, h.y, h.x.max(h.z))
            } else {
                (Vec3::Z, h.z, h.x.max(h.y))
            };
            let thin = h.x.min(h.y).min(h.z);
            let r = r.min(long).min(thin * 2.2).max(0.03);
            let a = b.rot * ax;
            let off = (long - r).max(0.0);
            ([b.pos - a * off, b.pos, b.pos + a * off], r)
        }
    }
}

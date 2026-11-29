//! Procedural world: height field, roads, river, material maps, object placement, colliders.
use crate::util::*;
use glam::{Vec2, Vec3};

pub const WORLD: f32 = 400.0;
pub const HALF: f32 = WORLD * 0.5;
/// Base height-map resolution.
pub const HM: usize = 1024;
/// Splat (material) map resolution.
pub const SM: usize = 2048;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Species {
    Spruce = 0,
    Pine = 1,
    Birch = 2,
    Sapling = 3,
    Bush = 4,
    DeadTree = 5,
    Larch = 6,
    Cedar = 7,
    Aspen = 8,
    Rowan = 9,
}

#[derive(Clone, Copy)]
pub struct TreeInst {
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: f32,
    pub species: Species,
    pub variant: u8,
    pub tint: [f32; 3],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PropKind {
    House,
    Shed,
    Banya,
    Well,
    Fence,
    WoodPile,
    Pole,
    Log,
    Stump,
    Rock,
    Bridge,
    HayStack,
    Barrel,
    Sign,
    Twig,
    Stones,
    FencePanel,
    WaterTower,
    Garage,
    SlabStack,
    RoadSlab,
    Cistern,
    Gate,
    BusStop,
    LampPost,
    Laundry,
    Chapel,
    GardenBed,
    Greenhouse,
    DryWall,
    /// a scanned thing from the `JUNK` table: `variant` is its row, `scale` = (size, pose, lean)
    Junk,
    /// something of the town's: `variant` is its model (see town.rs)
    Town,
}

/// Small things that lie about the village and can be knocked around.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LooseKind {
    Bucket,
    MilkCan,
    Bench,
    Stool,
    Tyre,
    Crate,
    Barrel,
    Sack,
    Wheelbarrow,
    Beehive,
    Doghouse,
    Cabbage,
    Pumpkin,
    Log,
    Basin,
    Tractor,
    Car,
}

#[derive(Clone, Copy)]
pub struct LooseInst {
    pub kind: LooseKind,
    /// a point on the ground
    pub pos: Vec3,
    pub yaw: f32,
    pub variant: u8,
}

/// Scanned things that stand and lie about a village and a depot: (model, fixed in place?, mass in kg).
/// The fixed ones stop the truck; the rest become loose bodies the moment something touches them.
pub const JUNK: &[(&str, bool, f32)] = &[
    ("pole_1", true, 0.0),
    ("pole_2", true, 0.0),
    ("pole_3", true, 0.0),
    ("lamp_post", true, 0.0),
    ("lamp_arm", true, 0.0),
    ("barrier_1", true, 0.0),
    ("barrier_2", true, 0.0),
    ("car_tarp", true, 0.0),
    ("compressor", true, 0.0),
    ("picnic", false, 70.0),
    ("tyre", false, 14.0),
    ("rim", false, 18.0),
    ("barrel_a", false, 24.0),
    ("barrel_b", false, 24.0),
    ("barrel_c", false, 30.0),
    ("stove", false, 28.0),
    ("trashcan", false, 9.0),
    ("crate_mil", false, 30.0),
    ("crate_1", false, 12.0),
    ("crate_2", false, 16.0),
    ("propane", false, 20.0),
    ("jerrycan", false, 8.0),
    ("generator", false, 45.0),
    ("handtruck", false, 14.0),
    ("powerbox", true, 0.0),
    ("ubox_1", true, 0.0),
    ("ubox_2", true, 0.0),
    ("manhole", true, 0.0),
    ("cement", false, 25.0),
    ("ladder", false, 9.0),
    ("trashbag", false, 5.0),
    ("bench", false, 18.0),
    ("bucket", false, 3.0),
    ("wcan", false, 2.0),
];
pub fn junk_id(name: &str) -> u8 {
    JUNK.iter().position(|j| j.0 == name).unwrap_or_else(|| panic!("no junk {name}")) as u8
}
/// How a piece of junk is turned before it is set down: 0 as modelled, 1 laid on its side.
pub fn junk_pose(pose: f32) -> glam::Quat {
    if pose > 0.5 { glam::Quat::from_rotation_x(std::f32::consts::FRAC_PI_2) } else { glam::Quat::IDENTITY }
}

#[derive(Clone, Copy)]
pub struct PropInst {
    pub kind: PropKind,
    pub pos: Vec3,
    pub yaw: f32,
    pub scale: Vec3,
    pub variant: u8,
}

/// Vertical cylinder collider (tree trunks, poles).
#[derive(Clone, Copy)]
pub struct CylCollider {
    pub x: f32,
    pub z: f32,
    pub r: f32,
    pub top: f32,
    /// index into `trees` when this is a tree trunk (u32::MAX otherwise)
    pub tree: u32,
    /// index into `props` of the object this belongs to (u32::MAX if none)
    pub prop: u32,
    /// light objects that fall apart when the truck hits them
    pub breakable: bool,
}
/// Yaw-rotated box collider (buildings).
#[derive(Clone, Copy)]
pub struct BoxCollider {
    pub center: Vec3,
    pub half: Vec3,
    pub yaw: f32,
    pub fragile: bool,
    /// index into `props` of the object this collider belongs to
    pub prop: usize,
}
/// Things wheels can drive onto: evaluated as an extra height layer.
#[derive(Clone, Copy)]
pub enum Overlay {
    /// Flat deck: centre, half extents (x along yaw dir, z across), yaw, top height.
    Deck { c: Vec2, half: Vec2, yaw: f32, top: f32 },
    /// Lying log: endpoints (xz), axis height, radius.
    Log { a: Vec2, b: Vec2, y: f32, r: f32 },
    /// Rock: centre, radii.
    Rock { c: Vec3, r: Vec3 },
    /// A deck that rises along its length (kerbs and pavements): the height is `top` at the centre.
    Ramp { c: Vec2, half: Vec2, yaw: f32, top: f32, slope: f32 },
}

pub struct MudZone {
    pub t0: f32,
    pub t1: f32,
    pub strength: f32,
    pub depth: f32,
    pub width: f32,
}

pub struct Road {
    pub path: Path,
    pub ctrl_s: Vec<f32>,
    pub half_width: f32,
    pub zones: Vec<MudZone>,
    pub overgrown: f32,
}

pub struct World {
    pub height: Vec<f32>,
    /// R = packed dirt, G = mud, B = rock/gravel, A = forest floor. Remainder is grass.
    pub splat: Vec<[u8; 4]>,
    /// R = wetness, G = sky visibility, B = grass density, A = road-ness (for decals)
    pub aux: Vec<[u8; 4]>,
    /// SM x SM ground detail: r dried cracked mud, g wheel track (<0.5) / grassy crown (>0.5), b leaf litter, a moss
    pub detail: Vec<[u8; 4]>,
    /// Water table height relative to base height (m). Negative = below ground.
    pub water_rel: Vec<f32>,
    /// Maximum sink depth of soft ground (m).
    pub mud_depth: Vec<f32>,
    /// River flow direction (xz) * speed, zero elsewhere.
    pub flow: Vec<[f32; 2]>,
    pub roads: Vec<Road>,
    pub river: Path,
    pub trees: Vec<TreeInst>,
    pub props: Vec<PropInst>,
    pub loose: Vec<LooseInst>,
    /// weather: how wet rain has made the ground (0..1) and how far the puddles have risen (m)
    pub rain_wet: f32,
    pub water_rise: f32,
    pub cyls: Vec<CylCollider>,
    pub boxes: Vec<BoxCollider>,
    pub overlays: Vec<Overlay>,
    /// street lamps: where the bulb hangs, and the collider that is zeroed when the lamp is knocked down
    pub lamps: Vec<(Vec3, u32)>,
    overlay_grid: Vec<Vec<u16>>,
    cyl_grid: Vec<Vec<u32>>,
    pub spawn: Vec3,
    pub spawn_yaw: f32,
    pub bridge_pos: Vec3,
    pub bridge_yaw: f32,
    /// the plan of the town: streets, buildings, holes in the asphalt
    pub town: crate::town::Plan,
}

/// Centre and half extents of the fenced industrial yard south of the road.
pub const YARD_C: Vec2 = Vec2::new(-48.0, 150.0);
pub const YARD_H: Vec2 = Vec2::new(17.5, 12.5);
fn box_dist(x: f32, z: f32, c: Vec2, h: Vec2) -> f32 {
    ((x - c.x).abs() - h.x).max((z - c.y).abs() - h.y)
}

const GRID_CELL: f32 = 8.0;
const GRID_N: usize = (WORLD / GRID_CELL) as usize;

#[inline]
fn hm_xy(i: usize, j: usize) -> Vec2 {
    Vec2::new((i as f32 + 0.5) / HM as f32 * WORLD - HALF, (j as f32 + 0.5) / HM as f32 * WORLD - HALF)
}

pub fn bilinear(data: &[f32], n: usize, x: f32, z: f32) -> f32 {
    let fx = ((x + HALF) / WORLD * n as f32 - 0.5).clamp(0.0, n as f32 - 1.001);
    let fz = ((z + HALF) / WORLD * n as f32 - 0.5).clamp(0.0, n as f32 - 1.001);
    let (i, j) = (fx as usize, fz as usize);
    let (u, v) = (fx - i as f32, fz - j as f32);
    let a = data[j * n + i];
    let b = data[j * n + i + 1];
    let c = data[(j + 1) * n + i];
    let d = data[(j + 1) * n + i + 1];
    lerp(lerp(a, b, u), lerp(c, d, u), v)
}

fn bilinear4(data: &[[u8; 4]], n: usize, x: f32, z: f32) -> [f32; 4] {
    let fx = ((x + HALF) / WORLD * n as f32 - 0.5).clamp(0.0, n as f32 - 1.001);
    let fz = ((z + HALF) / WORLD * n as f32 - 0.5).clamp(0.0, n as f32 - 1.001);
    let (i, j) = (fx as usize, fz as usize);
    let (u, v) = (fx - i as f32, fz - j as f32);
    let mut out = [0.0; 4];
    for k in 0..4 {
        let a = data[j * n + i][k] as f32;
        let b = data[j * n + i + 1][k] as f32;
        let c = data[(j + 1) * n + i][k] as f32;
        let d = data[(j + 1) * n + i + 1][k] as f32;
        out[k] = lerp(lerp(a, b, u), lerp(c, d, u), v) / 255.0;
    }
    out
}

/// Distance field to a path at height-map resolution: (distance, arc length, signed side).
pub struct PathField {
    pub dist: Vec<f32>,
    pub s: Vec<f32>,
    pub side: Vec<f32>,
}

pub fn path_field(path: &Path, n: usize, max_d: f32) -> PathField {
    let mut f = PathField { dist: vec![1e9; n * n], s: vec![0.0; n * n], side: vec![0.0; n * n] };
    let cell = WORLD / n as f32;
    let cnt = path.pts.len();
    let segs = if path.closed { cnt } else { cnt - 1 };
    for k in 0..segs {
        let a = path.pts[k];
        let b = path.pts[(k + 1) % cnt];
        let seg_len = (b - a).length();
        let lo = a.min(b) - Vec2::splat(max_d);
        let hi = a.max(b) + Vec2::splat(max_d);
        let i0 = (((lo.x + HALF) / cell).floor().max(0.0)) as usize;
        let i1 = (((hi.x + HALF) / cell).ceil().min(n as f32 - 1.0)).max(0.0) as usize;
        let j0 = (((lo.y + HALF) / cell).floor().max(0.0)) as usize;
        let j1 = (((hi.y + HALF) / cell).ceil().min(n as f32 - 1.0)).max(0.0) as usize;
        for j in j0..=j1 {
            for i in i0..=i1 {
                let p = Vec2::new((i as f32 + 0.5) * cell - HALF, (j as f32 + 0.5) * cell - HALF);
                let (d, t) = seg_dist(p, a, b);
                let idx = j * n + i;
                if d < f.dist[idx] {
                    f.dist[idx] = d;
                    f.s[idx] = path.dist[k] + t * seg_len;
                    let dir = b - a;
                    f.side[idx] = if dir.perp_dot(p - a) >= 0.0 { 1.0 } else { -1.0 };
                }
            }
        }
    }
    f
}

fn base_height(x: f32, z: f32) -> f32 {
    let mut h = 3.5 + fbm2(x / 150.0 + 3.1, z / 150.0 - 1.7, 3, 11, 0) * 7.0;
    h += fbm2(x / 38.0, z / 38.0, 4, 23, 0) * 1.5;
    h += fbm2(x / 9.0, z / 9.0, 3, 37, 0) * 0.22;
    // The big hill in the north-east.
    let d = Vec2::new(x - 85.0, z + 105.0).length() / 100.0;
    if d < 1.0 {
        let b = (1.0 - d * d) * (1.0 - d * d);
        h += b * 30.0 + b * ridged2(x / 30.0, z / 30.0, 3, 5, 0) * 4.0;
    }
    // A lower ridge to the north-west.
    let d2 = Vec2::new(x + 120.0, z + 150.0).length() / 90.0;
    if d2 < 1.0 {
        h += (1.0 - d2 * d2).powi(2) * 11.0;
    }
    // Gentle rise at the world border so that the horizon is closed by forest.
    let e = (x.abs().max(z.abs()) - 150.0).max(0.0) / 50.0;
    h += e * e * 5.0;
    h
}

/// Height of the far (non-playable) terrain.
pub fn far_height(x: f32, z: f32) -> f32 {
    let mut h = base_height(x.clamp(-HALF, HALF), z.clamp(-HALF, HALF));
    let out = (x.abs().max(z.abs()) - HALF).max(0.0);
    let k = smoothstep(0.0, 500.0, out);
    h += k * (fbm2(x / 520.0 + 7.0, z / 520.0, 4, 91, 0) * 0.5 + 0.35).max(0.0) * 150.0;
    h += k * fbm2(x / 140.0, z / 140.0, 3, 93, 0) * 18.0;
    h
}

impl World {
    pub fn generate() -> World {
        let t0 = std::time::Instant::now();
        let v = |x: f32, z: f32| Vec2::new(x, z);
        // ------------------------------------------------------------ paths
        let river_ctrl = [
            v(-230.0, -40.0), v(-175.0, -24.0), v(-136.0, -12.0), v(-96.0, 6.0), v(-50.0, 19.0), v(0.0, 12.0),
            v(45.0, 28.0), v(95.0, 40.0), v(139.0, 29.0), v(180.0, 40.0), v(232.0, 50.0),
        ];
        let river = Path::from_control(&river_ctrl, false, 1.0);
        let main_ctrl = [
            v(-120.0, 121.0), // 0 village
            v(-72.0, 127.0),  // 1
            v(-22.0, 112.0),  // 2 light mud
            v(28.0, 121.0),   // 3 forest, deeper mud
            v(88.0, 103.0),   // 4 the bog
            v(131.0, 64.0),   // 5 turn north
            v(140.0, 2.0),    // 6 past the ford
            v(122.0, -48.0),  // 7 hill climb starts
            v(97.0, -86.0),   // 8 steep
            v(42.0, -120.0),  // 9 hill shoulder
            v(-28.0, -112.0), // 10 descent
            v(-82.0, -82.0),  // 11 old trail
            v(-126.0, -44.0), // 12 before the bridge
            v(-140.0, 18.0),  // 13 after the bridge
            v(-152.0, 78.0),  // 14 back to the village
        ];
        let trail_ctrl = [v(-22.0, 112.0), v(-34.0, 78.0), v(-18.0, 44.0), v(-8.0, 14.0), v(-14.0, -22.0), v(-40.0, -66.0), v(-28.0, -112.0)];
        let mk_road = |ctrl: &[Vec2], closed: bool, half_width: f32, zones: Vec<MudZone>, overgrown: f32| -> Road {
            let path = Path::from_control(ctrl, closed, 1.0);
            // arc length at each control point
            let mut ctrl_s = Vec::new();
            for c in ctrl {
                let mut best = (1e9, 0.0);
                for (i, p) in path.pts.iter().enumerate() {
                    let d = (*p - *c).length();
                    if d < best.0 {
                        best = (d, path.dist[i]);
                    }
                }
                ctrl_s.push(best.1);
            }
            if closed {
                ctrl_s.push(path.length());
            }
            Road { path, ctrl_s, half_width, zones, overgrown }
        };
        let z = |t0: f32, t1: f32, strength: f32, depth: f32, width: f32| MudZone { t0, t1, strength, depth, width };
        let roads = vec![
            mk_road(
                &main_ctrl,
                true,
                2.7,
                vec![
                    z(0.02, 0.36, 0.62, 0.15, 3.0),
                    z(0.55, 0.95, 0.5, 0.16, 3.0),
                    z(1.35, 2.25, 0.65, 0.24, 3.6),
                    z(2.7, 3.55, 0.85, 0.36, 4.2),
                    z(3.72, 4.5, 1.0, 0.5, 6.5),
                    z(5.25, 5.9, 0.7, 0.3, 4.5),
                    z(6.5, 6.9, 0.4, 0.15, 3.0),
                    z(10.25, 11.5, 0.85, 0.36, 4.2),
                    z(12.85, 13.6, 0.6, 0.26, 3.6),
                ],
                0.0,
            ),
            mk_road(&trail_ctrl, false, 2.3, vec![z(0.3, 2.6, 0.9, 0.5, 4.0), z(3.3, 5.6, 0.8, 0.4, 3.6)], 1.0),
            // the village streets: one winding north and round to the chapel, one south towards the river
            mk_road(&[v(-106.0, 125.0), v(-105.0, 146.0), v(-114.0, 162.0), v(-132.0, 169.0), v(-150.0, 163.0), v(-161.0, 148.0), v(-163.0, 128.0)], false, 2.3, vec![], 0.3),
            mk_road(&[v(-86.0, 127.0), v(-83.0, 106.0), v(-88.0, 88.0), v(-98.0, 72.0), v(-106.0, 56.0)], false, 2.2, vec![], 0.45),
        ];
        const STREETS: std::ops::Range<usize> = 2..4;
        let chapel_at = v(-165.0, 112.0);

        // ------------------------------------------------------------ base heights
        let mut height = vec![0.0f32; HM * HM];
        par_rows(&mut height, HM, |j, row| {
            for i in 0..HM {
                let p = hm_xy(i, j);
                row[i] = base_height(p.x, p.y);
            }
        });

        // ------------------------------------------------------------ river valley
        let rf = path_field(&river, HM, 60.0);
        let river_len = river.length();
        let river_level = |s: f32| -0.9 - 1.5 * (s / river_len);
        let village_c = v(-122.0, 118.0);
        let mut water_abs = vec![-1000.0f32; HM * HM];
        let mut flow = vec![[0.0f32; 2]; HM * HM];
        // Where roads cross the river (for ford shaping).
        let ford_p = v(138.4, 29.0);
        let ford2_p = v(-8.5, 13.0);
        for j in 0..HM {
            for i in 0..HM {
                let idx = j * HM + i;
                let d = rf.dist[idx];
                if d > 59.0 {
                    continue;
                }
                let p = hm_xy(i, j);
                let s = rf.s[idx];
                let level = river_level(s);
                let fordness = (1.0 - smoothstep(6.0, 22.0, (p - ford_p).length())).max(1.0 - smoothstep(5.0, 18.0, (p - ford2_p).length()));
                let wn = fbm2(s / 23.0, 0.3, 2, 77, 0);
                let half_w = lerp(3.4 + wn * 1.2, 6.5, fordness);
                let depth = lerp(1.15 + wn * 0.35, 0.42, fordness);
                // channel profile
                let bed = if d < half_w {
                    let t = d / half_w;
                    -depth * (1.0 - t * t * t)
                } else {
                    let t = d - half_w;
                    // bank: quick rise then gentle
                    0.55 * smoothstep(0.0, 2.2, t) + 0.035 * t
                };
                let bed = bed + fbm2(p.x / 2.3, p.y / 2.3, 2, 55, 0) * 0.07;
                let k = 1.0 - smoothstep(9.0, 55.0, d);
                let target = level + bed;
                // Never raise terrain above its natural height by much far from the channel.
                height[idx] = lerp(height[idx], target, k);
                if d < half_w + 6.0 {
                    water_abs[idx] = level;
                    let (_, tan) = river.at(s);
                    let sp = lerp(0.9, 1.5, fordness) * (1.0 - smoothstep(half_w * 0.5, half_w + 1.0, d));
                    flow[idx] = [tan.x * sp, tan.y * sp];
                }
            }
        }

        // ------------------------------------------------------------ village clearing: flatten
        for j in 0..HM {
            for i in 0..HM {
                let p = hm_xy(i, j);
                let d = (p - village_c).length();
                if d < 80.0 {
                    let k = 1.0 - smoothstep(38.0, 78.0, d);
                    let idx = j * HM + i;
                    let flat = 4.6 + (p.x + 120.0) * 0.012 + fbm2(p.x / 20.0, p.y / 20.0, 2, 19, 0) * 0.35;
                    height[idx] = lerp(height[idx], flat, k * 0.92);
                }
            }
        }

        // ------------------------------------------------------------ the village stands on gentle ground
        let street_f: Vec<PathField> = STREETS.map(|k| path_field(&roads[k].path, 512, 44.0)).collect();
        let street_dist = |x: f32, z: f32| -> f32 {
            let mut d = (Vec2::new(x, z) - chapel_at).length() - 4.0;
            for f in &street_f {
                d = d.min(bilinear(&f.dist, 512, x, z));
            }
            d
        };
        {
            let mut blur = height.clone();
            for _ in 0..3 {
                let src = blur.clone();
                par_rows(&mut blur, HM, |j, row| {
                    for i in 0..HM {
                        let (mut a, mut n) = (0.0, 0.0);
                        for dj in -6i32..=6 {
                            for di in -6i32..=6 {
                                let (ii, jj) = ((i as i32 + di * 2).clamp(0, HM as i32 - 1) as usize, (j as i32 + dj * 2).clamp(0, HM as i32 - 1) as usize);
                                a += src[jj * HM + ii];
                                n += 1.0;
                            }
                        }
                        row[i] = a / n;
                    }
                });
            }
            for j in 0..HM {
                for i in 0..HM {
                    let p = hm_xy(i, j);
                    let d = street_dist(p.x, p.y);
                    if d < 40.0 {
                        let k = (1.0 - smoothstep(24.0, 40.0, d)) * 0.85 * smoothstep(5.0, 11.0, rf.dist[j * HM + i]);
                        let idx = j * HM + i;
                        height[idx] = lerp(height[idx], blur[idx], k);
                    }
                }
            }
        }

        // ------------------------------------------------------------ roads
        let mut road_mask = vec![0.0f32; HM * HM]; // 0..1 road surface
        let mut mud = vec![0.0f32; HM * HM];
        let mut mud_depth = vec![0.0f32; HM * HM];
        let mut wet = vec![0.0f32; HM * HM];
        let mut strip = vec![0.0f32; HM * HM]; // grass strip between the ruts
        let mut road_cd = vec![99.0f32; HM * HM]; // distance to the nearest road centre line
        let mut road_ov = vec![0.0f32; HM * HM]; // how overgrown that road is
        let mut zone_s = vec![0.0f32; HM * HM]; // mud zone strength along the road
        let mut pot_dry = vec![0.0f32; HM * HM]; // potholes that hold no water: they dry to cracked clay
        let bridge_s; // arc length of bridge centre on main road
        {
            // locate the bridge: main road point nearest to the river near control 12..13
            let r = &roads[0];
            let mut best = (1e9, 0.0);
            let (s0, s1) = (r.ctrl_s[12], r.ctrl_s[13]);
            let mut s = s0;
            while s < s1 {
                let (p, _) = r.path.at(s);
                let dd = bilinear(&rf.dist, HM, p.x, p.y);
                if dd < best.0 {
                    best = (dd, s);
                }
                s += 0.5;
            }
            bridge_s = best.1;
        }
        let (bridge_c, bridge_t) = roads[0].path.at(bridge_s);
        let bridge_half_len = 9.5;
        let bridge_level = river_level(bilinear(&rf.s, HM, bridge_c.x, bridge_c.y));
        let bridge_top = bridge_level + 1.55;

        for (ri, road) in roads.iter().enumerate() {
            let pf = path_field(&road.path, HM, 16.0);
            // Smoothed centre-line height profile.
            let len = road.path.length();
            let n = len.ceil() as usize + 1;
            let mut prof: Vec<f32> = (0..n).map(|k| {
                let (p, _) = road.path.at(k as f32);
                bilinear(&height, HM, p.x, p.y)
            }).collect();
            for _ in 0..3 {
                let src = prof.clone();
                for k in 0..n {
                    let mut acc = 0.0;
                    let mut wsum = 0.0;
                    for o in -7i32..=7 {
                        let kk = if road.path.closed { (k as i32 + o).rem_euclid(n as i32 - 1) as usize } else { (k as i32 + o).clamp(0, n as i32 - 1) as usize };
                        let w = 1.0 - (o.abs() as f32) / 8.0;
                        acc += src[kk] * w;
                        wsum += w;
                    }
                    prof[k] = acc / wsum;
                }
            }
            // Fords: follow the river bed where the road crosses water; bridge: ramp up to the deck.
            for k in 0..n {
                let (p, _) = road.path.at(k as f32);
                let dr = bilinear(&rf.dist, HM, p.x, p.y);
                if ri == 0 && (k as f32 - bridge_s).abs() < 40.0 {
                    let a = (k as f32 - bridge_s).abs();
                    let ramp = 1.0 - smoothstep(bridge_half_len - 1.0, bridge_half_len + 16.0, a);
                    prof[k] = lerp(prof[k], bridge_top - 0.04, ramp);
                } else if dr < 30.0 {
                    let natural = bilinear(&height, HM, p.x, p.y);
                    let kf = 1.0 - smoothstep(4.0, 26.0, dr);
                    prof[k] = lerp(prof[k], natural.min(prof[k]), kf);
                }
            }
            let prof_at = |s: f32| -> f32 {
                let s = s.clamp(0.0, (n - 1) as f32 - 0.001);
                let k = s as usize;
                lerp(prof[k], prof[(k + 1).min(n - 1)], s - k as f32)
            };
            let zone_at = |s: f32| -> (f32, f32, f32) {
                // returns (strength, depth, width)
                let mut out = (0.0f32, 0.0f32, 0.0f32);
                for zn in &road.zones {
                    let i0 = zn.t0.floor() as usize;
                    let i1 = zn.t1.floor() as usize;
                    let sa = lerp(road.ctrl_s[i0], road.ctrl_s[(i0 + 1).min(road.ctrl_s.len() - 1)], zn.t0.fract());
                    let sb = lerp(road.ctrl_s[i1], road.ctrl_s[(i1 + 1).min(road.ctrl_s.len() - 1)], zn.t1.fract());
                    let k = smoothstep(sa - 6.0, sa + 6.0, s) * (1.0 - smoothstep(sb - 6.0, sb + 6.0, s));
                    if k * zn.strength > out.0 {
                        out = (k * zn.strength, zn.depth, zn.width);
                    }
                }
                out
            };
            for j in 0..HM {
                for i in 0..HM {
                    let idx = j * HM + i;
                    let d = pf.dist[idx];
                    if d > 15.5 {
                        continue;
                    }
                    let p = hm_xy(i, j);
                    let s = pf.s[idx];
                    let lat = d * pf.side[idx];
                    let (zs, zd, zw) = zone_at(s);
                    let on_bridge = ri == 0 && (s - bridge_s).abs() < bridge_half_len + 0.5;
                    let dr = rf.dist[idx];
                    let in_river = dr < 7.0 && !on_bridge;
                    let edge_n = fbm2(p.x / 3.1, p.y / 3.1, 3, 61 + ri as u32, 0);
                    let hw = road.half_width + edge_n * 0.55;
                    // road bed flattening (not on the bridge span itself, where the terrain is the river)
                    if !(ri == 0 && (s - bridge_s).abs() < bridge_half_len - 0.5) {
                        let k = 1.0 - smoothstep(hw + 0.6, hw + 6.5, d);
                        let target = prof_at(s) - 0.05;
                        let kk = if ri == 0 && (s - bridge_s).abs() < bridge_half_len + 18.0 { 1.0 - smoothstep(hw + 1.2, hw + 4.0, d) } else { k };
                        height[idx] = lerp(height[idx], target, kk);
                    }
                    let surf = 1.0 - smoothstep(hw - 0.5, hw + 0.5, d);
                    // ruts and centre hump
                    let rut_n = 0.75 + 0.5 * fbm2(s / 7.0, lat.signum() * 3.0 + ri as f32 * 9.0, 2, 71, 0);
                    let rut_shape = (-((lat.abs() - 1.02) / 0.38).powi(2)).exp();
                    let hump = (-(lat / 0.5).powi(2)).exp();
                    let dry_rut = lerp(0.075, 0.13, road.overgrown) * rut_n * rut_n;
                    let rutd = lerp(dry_rut, 0.10 + zd * 0.22, zs) * rut_shape;
                    if !in_river && !on_bridge {
                        height[idx] += (-rutd + hump * 0.035 * (1.0 - zs)) * surf;
                    }
                    // potholes on the firm stretches: some hold rain water
                    if !in_river && !on_bridge && zs < 0.25 {
                        let pn = fbm2(p.x / 2.6 + 11.0, p.y / 2.6 - 4.0, 2, 97, 0);
                        let pot = smoothstep(0.28, 0.55, pn) * surf * (0.4 + 0.6 * rut_shape) * (1.0 - zs * 4.0);
                        height[idx] -= pot * 0.11;
                        if pot > 0.35 && fbm2(p.x / 19.0, p.y / 19.0, 1, 99, 0) > -0.1 {
                            water_abs[idx] = water_abs[idx].max(prof_at(s) - 0.05 - 0.115 - rutd);
                            wet[idx] = wet[idx].max(pot * 0.8);
                        } else {
                            pot_dry[idx] = pot_dry[idx].max(pot);
                        }
                    }
                    road_mask[idx] = road_mask[idx].max(surf);
                    if d < road_cd[idx] && !on_bridge && !in_river {
                        road_cd[idx] = d;
                        road_ov[idx] = road.overgrown;
                        zone_s[idx] = zs;
                    }
                    strip[idx] = strip[idx].max(surf * hump.max(1.0 - smoothstep(hw - 1.0, hw - 0.2, d)) * (0.35 + 0.65 * road.overgrown) * (1.0 - zs));
                    // mud
                    if zs > 0.0 && !on_bridge {
                        let mw = zw + edge_n * 1.3 + fbm2(p.x / 9.0, p.y / 9.0, 2, 83, 0) * 1.5;
                        let m = zs * (1.0 - smoothstep(mw * 0.45, mw, d));
                        let blob = fbm2(p.x / 4.2, p.y / 4.2, 3, 87, 0) * 0.5 + 0.5;
                        let m = saturate(m * (0.55 + blob * 0.9));
                        if m > mud[idx] {
                            mud[idx] = m;
                            mud_depth[idx] = zd * (0.35 + 0.65 * m) * (0.7 + 0.6 * blob);
                        }
                        wet[idx] = wet[idx].max(saturate(m * 1.2));
                        // puddles: broad shallow depressions, deeper in the ruts
                        if !in_river {
                            let pn = fbm2(p.x / 6.5 + 40.0, p.y / 6.5, 2, 89, 0);
                            let pud = smoothstep(0.02, 0.45, pn) * m;
                            let dep = pud * (0.07 + zd * 0.28) * (0.55 + 0.45 * rut_shape);
                            height[idx] -= dep;
                            // local water table sits just below the un-puddled road bed
                            let table = prof_at(s) - 0.05 - (0.05 + 0.10 * (1.0 - zs)) - rutd * 0.25;
                            if m > 0.25 {
                                water_abs[idx] = water_abs[idx].max(table);
                            }
                        }
                    }
                }
            }
        }

        // The industrial yard: a levelled, hard-packed compound with a slab track to the road.
        {
            let flat = bilinear(&height, HM, YARD_C.x, YARD_C.y);
            for j in 0..HM {
                for i in 0..HM {
                    let p = hm_xy(i, j);
                    let bd = box_dist(p.x, p.y, YARD_C, YARD_H);
                    if bd < 8.0 {
                        let idx = j * HM + i;
                        height[idx] = lerp(height[idx], flat, 1.0 - smoothstep(0.0, 7.5, bd));
                        road_mask[idx] = road_mask[idx].max((1.0 - smoothstep(-1.5, 0.5, bd)) * 0.85);
                    }
                    let td = box_dist(p.x, p.y, Vec2::new(YARD_C.x, YARD_C.y - YARD_H.y - 8.0), Vec2::new(2.2, 9.0));
                    if td < 1.0 {
                        let idx = j * HM + i;
                        road_mask[idx] = road_mask[idx].max(1.0 - smoothstep(-0.5, 1.0, td));
                    }
                }
            }
        }

        // The town north of the main road: level ground, a pad under every building, a bed for the streets.
        // (The forest below is sown on the ground as it was, so that not a tree of it moves for the town's sake.)
        let mut town = crate::town::plan();
        let town_f = crate::town::fields(&town);
        let height_pre = height.clone();
        crate::town::grade(&town, &town_f, &mut height, &mut water_abs);

        // An off-road bog south of the river (free exploration, very soft).
        {
            let c = v(52.0, 66.0);
            for j in 0..HM {
                for i in 0..HM {
                    let p = hm_xy(i, j);
                    let d = (p - c).length() + fbm2(p.x / 14.0, p.y / 14.0, 3, 101, 0) * 9.0;
                    if d < 30.0 {
                        let idx = j * HM + i;
                        let k = 1.0 - smoothstep(12.0, 28.0, d);
                        let flat = bilinear(&height, HM, c.x, c.y) - 0.25;
                        let hummock = fbm2(p.x / 3.0, p.y / 3.0, 3, 103, 0) * 0.16;
                        height[idx] = lerp(height[idx], flat + hummock, k);
                        mud[idx] = mud[idx].max(k * 0.9);
                        mud_depth[idx] = mud_depth[idx].max(k * 0.55);
                        wet[idx] = wet[idx].max(k);
                        if k > 0.3 {
                            water_abs[idx] = water_abs[idx].max(flat + 0.015);
                        }
                    }
                }
            }
        }

        // ------------------------------------------------------------ wetness near water, relative water table
        let mut water_rel = vec![-3.0f32; HM * HM];
        for idx in 0..HM * HM {
            let d = rf.dist[idx];
            if d < 16.0 {
                wet[idx] = wet[idx].max(1.0 - smoothstep(5.0, 15.0, d));
            }
            if water_abs[idx] > -900.0 {
                water_rel[idx] = (water_abs[idx] - height[idx]).clamp(-3.0, 4.0);
            }
        }
        // Soften the water table border so the bilinear-filtered surface doesn't spike at mask edges.
        {
            let src = water_rel.clone();
            for j in 1..HM - 1 {
                for i in 1..HM - 1 {
                    let idx = j * HM + i;
                    if water_abs[idx] <= -900.0 {
                        // extend neighbouring water level under dry ground
                        let mut best = -1000.0f32;
                        for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1), (-1, -1), (1, 1), (-1, 1), (1, -1)] {
                            let n = ((j as i32 + dy) as usize) * HM + (i as i32 + dx) as usize;
                            if water_abs[n] > -900.0 {
                                best = best.max(water_abs[n]);
                            }
                        }
                        if best > -900.0 {
                            water_rel[idx] = (best - height[idx]).clamp(-3.0, 4.0);
                        } else {
                            water_rel[idx] = src[idx];
                        }
                    }
                }
            }
        }

        // ------------------------------------------------------------ forest density & trees
        let river_ref = &rf;
        let road_mask_ref = &road_mask;
        let height_ref = &height_pre;
        let mud_ref = &mud;
        let slope_at = |x: f32, z: f32| -> f32 {
            let e = 0.8;
            let dx = bilinear(height_ref, HM, x + e, z) - bilinear(height_ref, HM, x - e, z);
            let dz = bilinear(height_ref, HM, x, z + e) - bilinear(height_ref, HM, x, z - e);
            (dx * dx + dz * dz).sqrt() / (2.0 * e)
        };
        let road_d: Vec<PathField> = roads.iter().map(|r| path_field(&r.path, 512, 12.0)).collect();
        let road_dist = |x: f32, z: f32| -> f32 {
            let mut d = 1e9f32;
            for (k, f) in road_d.iter().enumerate() {
                let dd = bilinear(&f.dist, 512, x, z) - (roads[k].half_width - 2.0);
                d = d.min(dd);
            }
            d
        };
        let hill_c = v(60.0, -116.0);
        let meadow = |x: f32, z: f32| -> f32 {
            // 1 = open meadow, 0 = forest
            let p = v(x, z);
            let mut m = 0.0f32;
            m = m.max(1.0 - smoothstep(34.0, 50.0, (p - village_c).length() + fbm2(x / 17.0, z / 17.0, 2, 201, 0) * 9.0));
            m = m.max(1.0 - smoothstep(13.0, 22.0, (p - hill_c).length() + fbm2(x / 11.0, z / 11.0, 2, 203, 0) * 6.0));
            m = m.max(1.0 - smoothstep(10.0, 26.0, (p - v(52.0, 66.0)).length() + fbm2(x / 14.0, z / 14.0, 3, 101, 0) * 9.0));
            m = m.max(1.0 - smoothstep(1.0, 6.0, box_dist(x, z, YARD_C, YARD_H)));
            m = m.max(1.0 - smoothstep(0.0, 2.5, box_dist(x, z, Vec2::new(YARD_C.x, YARD_C.y - YARD_H.y - 8.0), Vec2::new(3.6, 9.0))));
            m = m.max(1.0 - smoothstep(21.0, 33.0, street_dist(x, z) + fbm2(x / 13.0, z / 13.0, 2, 209, 0) * 7.0));
            let glade = fbm2(x / 55.0 + 9.0, z / 55.0, 2, 207, 0);
            m = m.max(smoothstep(0.42, 0.55, glade));
            m
        };
        let mut trees: Vec<TreeInst> = Vec::new();
        let mut cyls: Vec<CylCollider> = Vec::new();
        let mut rng = Rng::new(1234);
        let cell = 2.35f32;
        let nc = (WORLD / cell) as i32;
        for cj in 0..nc {
            for ci in 0..nc {
                let x = (ci as f32 + rng.f()) * cell - HALF;
                let z = (cj as f32 + rng.f()) * cell - HALF;
                if x.abs() > HALF - 2.0 || z.abs() > HALF - 2.0 {
                    continue;
                }
                let rd = road_dist(x, z);
                let rv = bilinear(&river_ref.dist, HM, x, z);
                let md = meadow(x, z);
                let border = smoothstep(150.0, 185.0, x.abs().max(z.abs()));
                let mut dens = 0.62 + 0.3 * fbm2(x / 30.0, z / 30.0, 2, 301, 0) + border * 0.3;
                dens *= 1.0 - md * 0.97;
                dens *= smoothstep(5.2, 8.6, rd);
                dens *= smoothstep(6.0, 10.5, rv);
                let sl = slope_at(x, z);
                dens *= 1.0 - smoothstep(0.55, 0.9, sl);
                let roll = rng.f();
                let h = bilinear(height_ref, HM, x, z);
                let wetn = 1.0 - smoothstep(8.0, 30.0, rv);
                let sp_n = fbm2(x / 60.0 + 5.0, z / 60.0, 2, 311, 0);
                let near_open = smoothstep(0.02, 0.5, md) + (1.0 - smoothstep(5.0, 14.0, rd)) * 0.6;
                // in the village a few birches, rowans and lilac stand between the houses
                let village = street_dist(x, z) + fbm2(x / 13.0, z / 13.0, 2, 209, 0) * 7.0 < 24.0;
                if village {
                    let ok = smoothstep(5.2, 8.6, rd) * smoothstep(6.0, 10.5, rv);
                    if roll < 0.075 * ok {
                        let species = if rng.chance(0.75) { Species::Birch } else { Species::Aspen };
                        let scale = rng.range(0.75, 1.1);
                        let g = rng.range(0.9, 1.1);
                        trees.push(TreeInst { pos: Vec3::new(x, h - 0.12, z), yaw: rng.range(0.0, 6.283), scale, species, variant: rng.int(3) as u8, tint: [g, g, g] });
                        cyls.push(CylCollider { x, z, r: 0.15 * scale, top: h + 6.0, tree: trees.len() as u32 - 1, prop: u32::MAX, breakable: false });
                    } else if roll < 0.17 * ok {
                        let species = if rng.chance(0.5) { Species::Rowan } else { Species::Bush };
                        let g = rng.range(0.9, 1.12);
                        trees.push(TreeInst { pos: Vec3::new(x, h - 0.05, z), yaw: rng.range(0.0, 6.283), scale: rng.range(0.8, 1.4), species, variant: rng.int(3) as u8, tint: [g, g, g * 0.95] });
                    }
                } else if roll < dens && box_dist(x, z, YARD_C, YARD_H) > 1.5 {
                    // big tree (the taiga is spruce and pine first; birch gathers at its edges and in the wet)
                    let birch_p = saturate(0.05 + wetn * 0.2 + near_open * 0.3 + sp_n * 0.18);
                    let pine_p = saturate(0.1 + smoothstep(9.0, 20.0, h) * 0.6 - sp_n * 0.2 - wetn * 0.3);
                    let r2 = rng.f();
                    // stands of the rarer species follow their own noise fields
                    let stand = fbm2(x / 45.0 - 3.0, z / 45.0 + 8.0, 2, 317, 0);
                    let species = if r2 < birch_p {
                        if stand > 0.12 || rng.chance(0.15) { Species::Aspen } else { Species::Birch }
                    } else if r2 < birch_p + pine_p {
                        if stand < -0.15 { Species::Cedar } else { Species::Pine }
                    } else if rng.chance(0.035) {
                        Species::DeadTree
                    } else if stand > 0.2 && rng.chance(0.6) {
                        Species::Larch
                    } else if stand < -0.25 && rng.chance(0.35) {
                        Species::Cedar
                    } else {
                        Species::Spruce
                    };
                    let scale = match species {
                        Species::Spruce | Species::Larch => rng.range(0.7, 1.3),
                        Species::Pine | Species::Cedar => rng.range(0.8, 1.25),
                        Species::Birch | Species::Aspen => rng.range(0.7, 1.2),
                        _ => rng.range(0.7, 1.1),
                    } * (1.0 + border * 0.25);
                    let g = rng.range(0.82, 1.1);
                    let tint = [g * rng.range(0.92, 1.08), g, g * rng.range(0.9, 1.05)];
                    trees.push(TreeInst { pos: Vec3::new(x, h - 0.12, z), yaw: rng.range(0.0, 6.283), scale, species, variant: rng.int(3) as u8, tint });
                    let r = match species {
                        Species::Spruce | Species::Larch => 0.2,
                        Species::Pine | Species::Cedar => 0.22,
                        Species::Birch | Species::Aspen => 0.15,
                        _ => 0.17,
                    } * scale;
                    cyls.push(CylCollider { x, z, r, top: h + 6.0, tree: trees.len() as u32 - 1, prop: u32::MAX, breakable: false });
                } else if roll < dens + 0.2 * (1.0 - md * 0.8) * smoothstep(2.6, 4.2, rd) * smoothstep(4.5, 7.5, rv) {
                    // undergrowth: saplings and bushes (no collision)
                    // thin young growth crowds the roadsides
                    let species = if rd < 10.0 && rng.chance(0.6) {
                        Species::Bush
                    } else if rng.chance(0.5) {
                        Species::Sapling
                    } else if rng.chance(0.25) {
                        Species::Rowan
                    } else {
                        Species::Bush
                    };
                    let g = rng.range(0.85, 1.12);
                    trees.push(TreeInst {
                        pos: Vec3::new(x, h - 0.05, z),
                        yaw: rng.range(0.0, 6.283),
                        scale: rng.range(0.6, 1.4),
                        species,
                        variant: rng.int(3) as u8,
                        tint: [g, g * rng.range(0.95, 1.05), g * 0.95],
                    });
                }
            }
        }

        // ---- the town: trees are set down on its levelled ground, those in the way taken out, its own planted
        {
            let mut gone = vec![false; trees.len()];
            for (ti, t) in trees.iter_mut().enumerate() {
                t.pos.y += bilinear(&height, HM, t.pos.x, t.pos.z) - bilinear(&height_pre, HM, t.pos.x, t.pos.z);
                let big = !matches!(t.species, Species::Sapling | Species::Bush | Species::Rowan);
                if crate::town::no_tree(&town, &town_f, t.pos.x, t.pos.z, big) {
                    t.scale = 0.0;
                    gone[ti] = true;
                }
            }
            for cy in cyls.iter_mut().filter(|c| c.tree != u32::MAX) {
                cy.top += bilinear(&height, HM, cy.x, cy.z) - bilinear(&height_pre, HM, cy.x, cy.z);
                if gone[cy.tree as usize] {
                    cy.r = 0.0;
                }
            }
            crate::town::plant(&town, &height, &mut trees, &mut cyls);
        }
        let height_ref = &height;
        let slope_at = |x: f32, z: f32| -> f32 {
            let e = 0.8;
            let dx = bilinear(height_ref, HM, x + e, z) - bilinear(height_ref, HM, x - e, z);
            let dz = bilinear(height_ref, HM, x, z + e) - bilinear(height_ref, HM, x, z - e);
            (dx * dx + dz * dz).sqrt() / (2.0 * e)
        };

        // ------------------------------------------------------------ canopy sky-visibility map
        let cn = 512usize;
        let mut canopy = vec![0.0f32; cn * cn];
        let mut leafy = vec![0.0f32; cn * cn]; // where broadleaf trees shed
        for t in &trees {
            if matches!(t.species, Species::Birch | Species::Aspen | Species::Rowan | Species::Bush) {
                let big = matches!(t.species, Species::Birch | Species::Aspen);
                let rad = if big { 4.6 * t.scale } else { 1.6 * t.scale };
                let cx = (t.pos.x + HALF) / WORLD * cn as f32;
                let cz = (t.pos.z + HALF) / WORLD * cn as f32;
                let rr = rad / WORLD * cn as f32;
                let r_i = rr.ceil() as i32 + 1;
                for dj in -r_i..=r_i {
                    for di in -r_i..=r_i {
                        let (i, j) = (cx as i32 + di, cz as i32 + dj);
                        if i < 0 || j < 0 || i >= cn as i32 || j >= cn as i32 {
                            continue;
                        }
                        let d = ((i as f32 + 0.5 - cx).powi(2) + (j as f32 + 0.5 - cz).powi(2)).sqrt() / rr;
                        if d < 1.0 {
                            leafy[j as usize * cn + i as usize] += (1.0 - d * d) * if big { 0.8 } else { 0.4 };
                        }
                    }
                }
            }
        }
        for t in &trees {
            let (rad, w) = match t.species {
                Species::Spruce => (2.6 * t.scale, 1.0),
                Species::Larch => (2.8 * t.scale, 0.6),
                Species::Pine | Species::Cedar => (3.2 * t.scale, 0.8),
                Species::Birch | Species::Aspen => (2.8 * t.scale, 0.7),
                Species::DeadTree => (1.0, 0.2),
                _ => (0.9 * t.scale, 0.25),
            };
            let cx = (t.pos.x + HALF) / WORLD * cn as f32;
            let cz = (t.pos.z + HALF) / WORLD * cn as f32;
            let rr = rad / WORLD * cn as f32 * 1.6;
            let r_i = rr.ceil() as i32 + 1;
            for dj in -r_i..=r_i {
                for di in -r_i..=r_i {
                    let (i, j) = (cx as i32 + di, cz as i32 + dj);
                    if i < 0 || j < 0 || i >= cn as i32 || j >= cn as i32 {
                        continue;
                    }
                    let d = ((i as f32 + 0.5 - cx).powi(2) + (j as f32 + 0.5 - cz).powi(2)).sqrt() / rr;
                    if d < 1.0 {
                        canopy[j as usize * cn + i as usize] += w * (1.0 - d * d) * 0.55;
                    }
                }
            }
        }
        // blur
        for _ in 0..2 {
            let src = canopy.clone();
            for j in 1..cn - 1 {
                for i in 1..cn - 1 {
                    let mut a = 0.0;
                    for dj in 0..3 {
                        for di in 0..3 {
                            a += src[(j + dj - 1) * cn + i + di - 1];
                        }
                    }
                    canopy[j * cn + i] = a / 9.0;
                }
            }
        }
        let canopy_at = |x: f32, z: f32| -> f32 { bilinear(&canopy, cn, x, z) };
        let leafy_at = |x: f32, z: f32| -> f32 { bilinear(&leafy, cn, x, z) };

        // ------------------------------------------------------------ splat & aux maps
        let mut splat = vec![[0u8; 4]; SM * SM];
        let mut aux = vec![[0u8; 4]; HM * HM];
        let mud_s = &mud;
        let wet_s = &wet;
        let strip_s = &strip;
        par_rows(&mut splat, SM, |j, row| {
            for i in 0..SM {
                let x = (i as f32 + 0.5) / SM as f32 * WORLD - HALF;
                let z = (j as f32 + 0.5) / SM as f32 * WORLD - HALF;
                let road = bilinear(road_mask_ref, HM, x, z);
                let m = bilinear(mud_s, HM, x, z);
                let st = bilinear(strip_s, HM, x, z);
                let sl = slope_at(x, z);
                let h = bilinear(height_ref, HM, x, z);
                let rv = bilinear(&river_ref.dist, HM, x, z);
                let n1 = fbm2(x / 2.2, z / 2.2, 3, 401, 0);
                let n2 = fbm2(x / 13.0, z / 13.0, 2, 403, 0);
                let cano = canopy_at(x, z);
                let mdw = meadow(x, z);
                let mut dirt = saturate(road * 1.25 + n1 * 0.35 * road) * (1.0 - st * smoothstep(-0.25, 0.25, n1 + 0.15));
                let mudv = saturate(m * 1.15 + n1 * 0.25 * m);
                let mut rock = smoothstep(0.42, 0.75, sl + n1 * 0.12) + smoothstep(24.0, 31.0, h + n2 * 4.0) * 0.5;
                // river bed gravel
                rock = rock.max((1.0 - smoothstep(3.0, 6.5, rv)) * (0.75 + 0.25 * n1));
                // stony patches on the hill road
                rock = rock.max(road * smoothstep(9.0, 16.0, h) * smoothstep(-0.1, 0.4, n2 + n1 * 0.4) * 0.8);
                let rock = saturate(rock) * (1.0 - mudv);
                dirt = dirt.max((1.0 - smoothstep(5.0, 9.0, rv)) * 0.5 * (1.0 - rock));
                let dirt = saturate(dirt) * (1.0 - mudv) * (1.0 - rock);
                let forest = saturate(smoothstep(0.25, 0.8, cano + n1 * 0.2) * (1.0 - mdw)) * (1.0 - dirt - mudv - rock).max(0.0);
                row[i] = [(dirt * 255.0) as u8, (mudv * 255.0) as u8, (rock * 255.0) as u8, (forest * 255.0) as u8];
            }
        });
        for j in 0..HM {
            for i in 0..HM {
                let idx = j * HM + i;
                let p = hm_xy(i, j);
                let cano = canopy_at(p.x, p.y);
                let vis = (-cano * 1.0).exp();
                let s = bilinear4(&splat, SM, p.x, p.y);
                let mdw = meadow(p.x, p.y);
                let rv = rf.dist[idx];
                let mut grass = (1.0 - s[0] * 1.6 - s[1] * 2.2 - s[2] * 1.5).max(0.0);
                grass *= lerp(0.38, 1.0, saturate(vis * 1.2 + mdw));
                grass *= smoothstep(4.2, 6.5, rv).max(0.0);
                grass = grass.max(strip[idx] * 0.6 * (1.0 - s[1] * 2.0).max(0.0));
                let w = wet_s[idx].max(saturate(s[1] * 1.1));
                aux[idx] = [(w * 255.0) as u8, (vis * 255.0) as u8, (saturate(grass) * 255.0) as u8, (road_mask[idx] * 255.0) as u8];
            }
        }
        let _ = mud_ref;
        // ground detail: what the splat map is too coarse to say
        let mut detail = vec![[0u8; 4]; SM * SM];
        {
            let (road_cd, road_ov, zone_s, pot_dry) = (&road_cd, &road_ov, &zone_s, &pot_dry);
            par_rows(&mut detail, SM, |j, row| {
                for i in 0..SM {
                    let x = (i as f32 + 0.5) / SM as f32 * WORLD - HALF;
                    let z = (j as f32 + 0.5) / SM as f32 * WORLD - HALF;
                    let road = bilinear(road_mask_ref, HM, x, z);
                    let m = bilinear(mud_s, HM, x, z);
                    let w = bilinear(wet_s, HM, x, z);
                    let rv = bilinear(&river_ref.dist, HM, x, z);
                    let cano = canopy_at(x, z);
                    let mdw = meadow(x, z);
                    let n1 = fbm2(x / 2.2, z / 2.2, 3, 401, 0);
                    let n3 = fbm2(x / 0.55, z / 0.55, 2, 411, 0);
                    let n4 = fbm2(x / 7.5, z / 7.5, 3, 413, 0);
                    // --- wheel tracks and the grassy crown between them
                    let cd = bilinear(road_cd, HM, x, z);
                    let ov = bilinear(road_ov, HM, x, z);
                    let zs = bilinear(zone_s, HM, x, z);
                    let crown = (-(cd / 0.56).powi(2)).exp() * saturate(road * 1.5) * (1.0 - zs * 0.45) * (1.0 - smoothstep(0.12, 0.42, m));
                    // the crown comes and goes along the road and is ragged at the edges
                    let crown = saturate(crown * (0.75 + 0.6 * ov) * (0.55 + 0.9 * saturate(n4 + 0.55)) + n3 * 0.22 * crown);
                    let track = (-((cd - 1.02) / 0.36).powi(2)).exp() * saturate(road * 1.5);
                    let track = saturate(track * (0.8 + 0.4 * n1));
                    let g = 0.5 + 0.5 * crown - 0.5 * track;
                    // --- dried, cracked mud: rims of the mud holes, dried-out potholes, bare sunny patches
                    let rim = smoothstep(0.03, 0.16, m) * (1.0 - smoothstep(0.3, 0.55, m)) * smoothstep(0.05, 0.4, fbm2(x / 5.5 + 7.0, z / 5.5, 3, 421, 0) + n3 * 0.15);
                    let pot = bilinear(pot_dry, HM, x, z);
                    let bare = smoothstep(0.32, 0.56, n4 + n1 * 0.25) * road * (1.0 - zs) * (0.2 + 0.8 * track) * 0.7;
                    // a crust forms over the mud holes too, wherever water does not stand
                    let crust = smoothstep(0.26, 0.52, fbm2(x / 3.4, z / 3.4, 3, 419, 0) + n3 * 0.12) * saturate(m * 3.0) * (1.0 - 0.85 * track * zs);
                    let wr = bilinear(&water_rel, HM, x, z);
                    let _ = w;
                    let dry = saturate(rim.max(pot * 1.6).max(bare).max(crust)) * (1.0 - smoothstep(-0.07, -0.02, wr)) * (1.0 - smoothstep(0.3, 0.6, crown));
                    let dry = dry * smoothstep(4.0, 9.0, rv);
                    // --- leaf litter under the broadleaf trees, drifting onto the road edge
                    let lf = leafy_at(x, z);
                    let leaf = smoothstep(0.15, 1.0, lf * (0.75 + 0.5 * n4) + n1 * 0.3 + n3 * 0.12) * (1.0 - saturate(m * 2.0)) * (1.0 - road * 0.65) * smoothstep(3.5, 6.0, rv);
                    // --- moss: deep shade, damp ground, river banks
                    let damp = (1.0 - smoothstep(7.0, 26.0, rv)) * 0.5;
                    let moss = smoothstep(0.42, 0.78, cano.min(1.0) * 0.3 + damp + n4 * 0.62 + n3 * 0.14) * (1.0 - mdw) * (1.0 - saturate(road * 1.6)) * (1.0 - saturate(m * 2.0)) * (1.0 - leaf * 0.8) * smoothstep(3.5, 6.5, rv);
                    row[i] = [(dry * 255.0) as u8, (saturate(g) * 255.0) as u8, (saturate(leaf) * 255.0) as u8, (saturate(moss) * 255.0) as u8];
                }
            });
        }

        crate::town::paint(&town, &town_f, &mut splat, &mut aux, &mut detail);

        // ------------------------------------------------------------ props
        let mut props: Vec<PropInst> = Vec::new();
        let mut boxes: Vec<BoxCollider> = Vec::new();
        let mut overlays: Vec<Overlay> = Vec::new();
        let hgt = |x: f32, z: f32| bilinear(&height, HM, x, z);
        // Village houses: placed alongside the road through the village, facing it.
        let main = &roads[0];
        let add_house = |props: &mut Vec<PropInst>, boxes: &mut Vec<BoxCollider>, cyls: &mut Vec<CylCollider>, kind: PropKind, s: f32, side: f32, off: f32, variant: u8, rng: &mut Rng| {
            let (p, t) = main.path.at(s.rem_euclid(main.path.length()));
            let nrm = Vec2::new(-t.y, t.x) * side;
            let c = p + nrm * off;
            // face the road: house local +z looks toward the road
            let yaw = (-nrm.x).atan2(-nrm.y) + rng.sf() * 0.08;
            let y = hgt(c.x, c.y);
            let half = match kind {
                PropKind::House => Vec3::new(4.4, 3.0, 3.4),
                PropKind::Shed => Vec3::new(2.6, 2.0, 2.0),
                PropKind::Banya => Vec3::new(2.4, 2.0, 2.0),
                _ => Vec3::new(1.0, 1.0, 1.0),
            };
            props.push(PropInst { kind, pos: Vec3::new(c.x, y, c.y), yaw, scale: Vec3::ONE, variant });
            boxes.push(BoxCollider { center: Vec3::new(c.x, y + half.y, c.y), half, yaw, fragile: false, prop: props.len() - 1 });
            let _ = cyls;
        };
        let len = main.path.length();
        let s_v = main.ctrl_s[0];
        add_house(&mut props, &mut boxes, &mut cyls, PropKind::House, s_v - 4.0, 1.0, 12.5, 0, &mut rng);
        add_house(&mut props, &mut boxes, &mut cyls, PropKind::House, s_v + 20.0, -1.0, 13.0, 1, &mut rng);
        add_house(&mut props, &mut boxes, &mut cyls, PropKind::House, s_v + 40.0, 1.0, 13.5, 2, &mut rng);
        add_house(&mut props, &mut boxes, &mut cyls, PropKind::House, len - 26.0, -1.0, 13.0, 3, &mut rng);
        add_house(&mut props, &mut boxes, &mut cyls, PropKind::House, len - 48.0, 1.0, 14.0, 1, &mut rng);
        add_house(&mut props, &mut boxes, &mut cyls, PropKind::Shed, s_v + 9.0, 1.0, 22.0, 0, &mut rng);
        add_house(&mut props, &mut boxes, &mut cyls, PropKind::Shed, s_v + 31.0, -1.0, 23.0, 1, &mut rng);
        add_house(&mut props, &mut boxes, &mut cyls, PropKind::Banya, len - 14.0, -1.0, 25.0, 0, &mut rng);
        add_house(&mut props, &mut boxes, &mut cyls, PropKind::Shed, len - 40.0, -1.0, 24.0, 2, &mut rng);
        // washing lines beside some of the houses
        {
            let houses: Vec<PropInst> = props.iter().filter(|p| p.kind == PropKind::House).copied().collect();
            for (k, h) in houses.iter().enumerate() {
                if k % 2 == 1 {
                    continue;
                }
                let right = Vec2::new(h.yaw.cos(), -h.yaw.sin());
                let fwd = Vec2::new(h.yaw.sin(), h.yaw.cos());
                let c = Vec2::new(h.pos.x, h.pos.z) - right * 7.6 + fwd * 0.5;
                props.push(PropInst { kind: PropKind::Laundry, pos: Vec3::new(c.x, hgt(c.x, c.y), c.y), yaw: h.yaw + 1.2, scale: Vec3::ONE, variant: 0 });
                cyls.push(CylCollider { x: c.x, z: c.y, r: 1.2, top: hgt(c.x, c.y) + 2.0, tree: u32::MAX, prop: props.len() as u32 - 1, breakable: true });
            }
        }
        // Fences along the village road, wood piles, well, hay stacks.
        {
            let mut s = len - 62.0;
            while s < len + 56.0 {
                for side in [-1.0f32, 1.0] {
                    let (p, t) = main.path.at(s.rem_euclid(len));
                    let nrm = Vec2::new(-t.y, t.x) * side;
                    let c = p + nrm * 6.6;
                    // gaps in front of houses
                    let gap = fbm2(s / 9.0, side * 3.0, 1, 505, 0) > 0.28;
                    // no fence across the mouth of a side street
                    if !gap && street_f.iter().all(|f| bilinear(&f.dist, 512, c.x, c.y) > 5.0) {
                        let yaw = (-t.y).atan2(t.x);
                        props.push(PropInst { kind: PropKind::Fence, pos: Vec3::new(c.x, hgt(c.x, c.y), c.y), yaw, scale: Vec3::ONE, variant: rng.int(3) as u8 });
                        // thin collider
                        boxes.push(BoxCollider { center: Vec3::new(c.x, hgt(c.x, c.y) + 0.6, c.y), half: Vec3::new(1.5, 0.6, 0.07), yaw, fragile: true, prop: props.len() - 1 });
                    }
                }
                s += 3.0;
            }
            let put = |kind: PropKind, s: f32, side: f32, off: f32, rad: f32, variant: u8, props: &mut Vec<PropInst>, cyls: &mut Vec<CylCollider>, rng: &mut Rng| {
                let (p, t) = main.path.at(s.rem_euclid(len));
                let nrm = Vec2::new(-t.y, t.x) * side;
                let c = p + nrm * off;
                let y = hgt(c.x, c.y);
                props.push(PropInst { kind, pos: Vec3::new(c.x, y, c.y), yaw: rng.range(0.0, 6.28), scale: Vec3::ONE, variant });
                if rad > 0.0 {
                    let breakable = matches!(kind, PropKind::WoodPile | PropKind::Barrel | PropKind::Sign | PropKind::HayStack);
                    cyls.push(CylCollider { x: c.x, z: c.y, r: if kind == PropKind::Sign { 0.12 } else { rad }, top: y + 2.0, tree: u32::MAX, prop: props.len() as u32 - 1, breakable });
                }
            };
            put(PropKind::Well, s_v + 8.0, -1.0, 9.5, 0.9, 0, &mut props, &mut cyls, &mut rng);
            put(PropKind::WoodPile, s_v + 2.0, 1.0, 19.5, 1.0, 0, &mut props, &mut cyls, &mut rng);
            put(PropKind::WoodPile, s_v + 27.0, -1.0, 9.0, 1.0, 1, &mut props, &mut cyls, &mut rng);
            put(PropKind::WoodPile, len - 31.0, -1.0, 20.0, 1.0, 0, &mut props, &mut cyls, &mut rng);
            put(PropKind::HayStack, s_v + 47.0, -1.0, 15.0, 1.7, 0, &mut props, &mut cyls, &mut rng);
            put(PropKind::HayStack, s_v + 52.0, -1.0, 19.5, 1.7, 1, &mut props, &mut cyls, &mut rng);
            put(PropKind::HayStack, len - 58.0, 1.0, 22.0, 1.7, 0, &mut props, &mut cyls, &mut rng);
            put(PropKind::Barrel, s_v + 13.0, 1.0, 8.6, 0.35, 0, &mut props, &mut cyls, &mut rng);
            put(PropKind::Barrel, s_v + 13.8, 1.0, 9.1, 0.35, 1, &mut props, &mut cyls, &mut rng);
            put(PropKind::Barrel, len - 20.0, -1.0, 8.4, 0.35, 0, &mut props, &mut cyls, &mut rng);
            // utility poles along the road out of the village
            let mut s = len - 70.0;
            while s < len + 150.0 {
                let (p, t) = main.path.at(s.rem_euclid(len));
                let nrm = Vec2::new(-t.y, t.x);
                let c = p + nrm * 5.2;
                let y = hgt(c.x, c.y);
                let yaw = (-t.y).atan2(t.x);
                props.push(PropInst { kind: PropKind::Pole, pos: Vec3::new(c.x, y, c.y), yaw, scale: Vec3::ONE, variant: 0 });
                cyls.push(CylCollider { x: c.x, z: c.y, r: 0.14, top: y + 7.0, tree: u32::MAX, prop: props.len() as u32 - 1, breakable: false });
                s += 27.0;
            }
            // road sign at the village exit
            put(PropKind::Sign, s_v + 62.0, 1.0, 4.4, 0.06, 0, &mut props, &mut cyls, &mut rng);
        }
        // ---- the streets: a homestead on every lot, each with its own clutter
        let mut loose: Vec<LooseInst> = Vec::new();
        {
            let mut rng = Rng::new(9090);
            let main_f = path_field(&roads[0].path, 512, 30.0);
            // is there room here? (not on a road, not on top of something already built)
            let clear = |c: Vec2, r: f32, boxes: &Vec<BoxCollider>, cyls: &Vec<CylCollider>, own_street: usize| -> bool {
                if bilinear(&main_f.dist, 512, c.x, c.y) < r + 3.5 || box_dist(c.x, c.y, YARD_C, YARD_H) < r + 6.0 {
                    return false;
                }
                for (k, f) in street_f.iter().enumerate() {
                    if k != own_street && bilinear(&f.dist, 512, c.x, c.y) < r + 3.0 {
                        return false;
                    }
                }
                if boxes.iter().any(|b| b.half.x > 0.0 && (Vec2::new(b.center.x, b.center.z) - c).length() < r + b.half.x.max(b.half.z) + 1.0) {
                    return false;
                }
                !cyls.iter().any(|cy| cy.tree == u32::MAX && (Vec2::new(cy.x, cy.z) - c).length() < r + cy.r + 0.6)
            };
            let drop = |loose: &mut Vec<LooseInst>, kind: LooseKind, c: Vec2, yaw: f32, variant: u8| {
                loose.push(LooseInst { kind, pos: Vec3::new(c.x, hgt(c.x, c.y), c.y), yaw, variant });
            };
            // clutter round a house: `c` its centre, `fw` towards the street, `rt` along the front
            let clutter = |loose: &mut Vec<LooseInst>, rng: &mut Rng, c: Vec2, fw: Vec2, rt: Vec2, yaw: f32| {
                // a bench under the front windows, pails by the porch
                if rng.chance(0.8) {
                    drop(loose, LooseKind::Bench, c + fw * 4.5 + rt * rng.range(-2.4, -0.6), yaw, 0);
                }
                for _ in 0..rng.int(3) {
                    drop(loose, LooseKind::Bucket, c + fw * rng.range(4.4, 5.4) + rt * rng.range(1.2, 3.8), rng.range(0.0, 6.28), 0);
                }
                if rng.chance(0.6) {
                    let q = c + fw * rng.range(4.2, 5.2) + rt * rng.range(3.0, 4.6);
                    drop(loose, LooseKind::MilkCan, q, rng.range(0.0, 6.28), 0);
                    if rng.chance(0.5) {
                        drop(loose, LooseKind::MilkCan, q + rt * 0.42, rng.range(0.0, 6.28), 0);
                    }
                }
                // a rain barrel at a back corner, a wash basin, a stool
                if rng.chance(0.7) {
                    drop(loose, LooseKind::Barrel, c - fw * 3.7 + rt * 5.5 * if rng.chance(0.5) { 1.0 } else { -1.0 }, 0.0, rng.int(2) as u8);
                }
                if rng.chance(0.5) {
                    drop(loose, LooseKind::Basin, c + rt * rng.range(5.4, 6.4) + fw * rng.range(-1.0, 2.0), 0.0, 0);
                }
                if rng.chance(0.5) {
                    drop(loose, LooseKind::Stool, c + rt * rng.range(-6.2, -5.2) + fw * rng.range(-1.0, 2.5), rng.range(0.0, 6.28), 0);
                }
                // behind the house: crates, sacks, old tyres, a barrow
                let back = c - fw * rng.range(5.5, 7.5) + rt * rng.range(-3.5, 3.5);
                for k in 0..rng.int(4) {
                    drop(loose, LooseKind::Crate, back + rt * (k as f32 * 0.75) + fw * rng.sf() * 0.2, rng.sf() * 0.3 + yaw, 0);
                }
                for _ in 0..rng.int(3) {
                    drop(loose, LooseKind::Sack, back - fw * rng.range(0.6, 1.6) + rt * rng.range(-1.5, 1.5), rng.range(0.0, 6.28), 0);
                }
                if rng.chance(0.45) {
                    let q = c - fw * rng.range(4.5, 8.0) + rt * rng.range(-6.5, 6.5);
                    for k in 0..1 + rng.int(3) {
                        drop(loose, LooseKind::Tyre, q + Vec2::new(rng.sf(), rng.sf()) * (0.9 * k as f32), 0.0, 0);
                    }
                }
                if rng.chance(0.4) {
                    drop(loose, LooseKind::Wheelbarrow, c - fw * rng.range(4.5, 7.0) + rt * rng.range(-6.0, 6.0), rng.range(0.0, 6.28), 0);
                }
                if rng.chance(0.35) {
                    drop(loose, LooseKind::Doghouse, c + fw * rng.range(1.0, 3.0) + rt * rng.range(6.2, 7.4), yaw + rng.sf() * 0.4, 0);
                }
            };
            for (si, k) in STREETS.enumerate() {
                let road = &roads[k];
                let len = road.path.length();
                let mut lot = 0;
                let mut s = 17.0;
                while s < len - 5.0 {
                    for side in [-1.0f32, 1.0] {
                        lot += 1;
                        let (p, t) = road.path.at(s + side * 2.5);
                        let nrm = Vec2::new(-t.y, t.x) * side;
                        let c = p + nrm * rng.range(12.0, 13.5);
                        if !clear(c, 6.5, &boxes, &cyls, si) {
                            continue;
                        }
                        // the house faces the street
                        let yaw = (-nrm.x).atan2(-nrm.y) + rng.sf() * 0.06;
                        let (fw, rt) = (-nrm, Vec2::new(yaw.cos(), -yaw.sin()));
                        let y = hgt(c.x, c.y);
                        props.push(PropInst { kind: PropKind::House, pos: Vec3::new(c.x, y, c.y), yaw, scale: Vec3::ONE, variant: rng.int(4) as u8 });
                        boxes.push(BoxCollider { center: Vec3::new(c.x, y + 3.0, c.y), half: Vec3::new(4.4, 3.0, 3.4), yaw, fragile: false, prop: props.len() - 1 });
                        // picket fence along the front, with a gap for the gate
                        let fyaw = (-t.y).atan2(t.x);
                        for o in [-7.5f32, -4.5, 4.5, 7.5] {
                            let q = p + t * (side * 2.5 + o) + nrm * 5.4;
                            if bilinear(&main_f.dist, 512, q.x, q.y) > 5.5 && street_f.iter().enumerate().all(|(k, f)| bilinear(&f.dist, 512, q.x, q.y) > if k == si { 4.6 } else { 5.0 }) {
                                props.push(PropInst { kind: PropKind::Fence, pos: Vec3::new(q.x, hgt(q.x, q.y), q.y), yaw: fyaw, scale: Vec3::ONE, variant: rng.int(3) as u8 });
                                boxes.push(BoxCollider { center: Vec3::new(q.x, hgt(q.x, q.y) + 0.6, q.y), half: Vec3::new(1.5, 0.6, 0.07), yaw: fyaw, fragile: true, prop: props.len() - 1 });
                            }
                        }
                        clutter(&mut loose, &mut rng, c, fw, rt, yaw);
                        // outbuilding and firewood at the back of the lot
                        let back = c - fw * rng.range(10.5, 12.0) + rt * rng.range(-3.0, 3.0);
                        if rng.chance(0.75) && clear(back, 3.2, &boxes, &cyls, usize::MAX) {
                            let banya = rng.chance(0.25);
                            let (kind, half) = if banya { (PropKind::Banya, Vec3::new(2.4, 2.0, 2.0)) } else { (PropKind::Shed, Vec3::new(2.6, 2.0, 2.0)) };
                            let by = hgt(back.x, back.y);
                            let syaw = yaw + rng.sf() * 0.15;
                            props.push(PropInst { kind, pos: Vec3::new(back.x, by, back.y), yaw: syaw, scale: Vec3::ONE, variant: rng.int(3) as u8 });
                            boxes.push(BoxCollider { center: Vec3::new(back.x, by + half.y, back.y), half, yaw: syaw, fragile: false, prop: props.len() - 1 });
                            let wp = back + rt * 5.6 + fw * rng.sf();
                            if rng.chance(0.7) && clear(wp, 1.1, &boxes, &cyls, usize::MAX) {
                                props.push(PropInst { kind: PropKind::WoodPile, pos: Vec3::new(wp.x, hgt(wp.x, wp.y), wp.y), yaw: syaw + 1.57, scale: Vec3::ONE, variant: rng.int(2) as u8 });
                                cyls.push(CylCollider { x: wp.x, z: wp.y, r: 1.0, top: hgt(wp.x, wp.y) + 2.0, tree: u32::MAX, prop: props.len() as u32 - 1, breakable: true });
                                // split logs lying where they were chopped
                                for _ in 0..3 + rng.int(5) {
                                    drop(&mut loose, LooseKind::Log, wp + fw * rng.range(1.2, 2.6) + rt * rng.range(-1.3, 1.3), rng.range(0.0, 6.28), rng.int(2) as u8);
                                }
                            }
                        }
                        // kitchen garden beside the house
                        let gs = if lot % 2 == 0 { 1.0 } else { -1.0 };
                        let gc = c + rt * gs * rng.range(9.0, 10.0) - fw * rng.range(0.0, 3.0);
                        if clear(gc, 3.4, &boxes, &cyls, usize::MAX) {
                            if rng.chance(0.25) {
                                let gy = hgt(gc.x, gc.y);
                                props.push(PropInst { kind: PropKind::Greenhouse, pos: Vec3::new(gc.x, gy, gc.y), yaw, scale: Vec3::ONE, variant: 0 });
                                boxes.push(BoxCollider { center: Vec3::new(gc.x, gy + 1.0, gc.y), half: Vec3::new(1.5, 1.0, 3.0), yaw, fragile: false, prop: props.len() - 1 });
                            } else {
                                props.push(PropInst { kind: PropKind::GardenBed, pos: Vec3::new(gc.x, hgt(gc.x, gc.y), gc.y), yaw, scale: Vec3::ONE, variant: rng.int(3) as u8 });
                                // raised beds are solid earth in a board frame: a wheel climbs onto them
                                overlays.push(Overlay::Deck { c: gc, half: Vec2::new(1.9, 2.95), yaw, top: hgt(gc.x, gc.y) + 0.16 });
                                // what has grown on the end rows
                                let pumpkins = rng.chance(0.4);
                                for row in [-1.5f32, 1.5] {
                                    for kx in 0..5 {
                                        if rng.chance(0.8) {
                                            let q = gc + rt * (row + rng.sf() * 0.08) + fw * (-2.2 + kx as f32 * 1.1 + rng.sf() * 0.15);
                                            drop(&mut loose, if pumpkins && row > 0.0 { LooseKind::Pumpkin } else { LooseKind::Cabbage }, q, rng.range(0.0, 6.28), 0);
                                        }
                                    }
                                }
                            }
                        }
                        // some keep bees
                        if rng.chance(0.22) {
                            let bc = c - fw * rng.range(7.0, 9.0) - rt * gs * rng.range(5.0, 7.0);
                            for kx in 0..3 + rng.int(3) {
                                let q = bc + rt * (kx as f32 * 1.1);
                                if clear(q, 0.5, &boxes, &cyls, usize::MAX) {
                                    drop(&mut loose, LooseKind::Beehive, q, yaw + rng.sf() * 0.2, rng.int(4) as u8);
                                }
                            }
                        }
                        if rng.chance(0.3) {
                            let lc = c - rt * gs * 8.6 + fw * 0.5;
                            if clear(lc, 2.0, &boxes, &cyls, usize::MAX) {
                                props.push(PropInst { kind: PropKind::Laundry, pos: Vec3::new(lc.x, hgt(lc.x, lc.y), lc.y), yaw: yaw + 1.3, scale: Vec3::ONE, variant: 0 });
                                cyls.push(CylCollider { x: lc.x, z: lc.y, r: 1.2, top: hgt(lc.x, lc.y) + 2.0, tree: u32::MAX, prop: props.len() as u32 - 1, breakable: true });
                            }
                        }
                    }
                    s += rng.range(16.5, 19.0);
                }
                // a well half way along, power poles down one side
                let (wp, wt) = road.path.at(len * 0.5);
                let wc = wp + Vec2::new(-wt.y, wt.x) * 4.6;
                if clear(wc, 1.0, &boxes, &cyls, si) {
                    props.push(PropInst { kind: PropKind::Well, pos: Vec3::new(wc.x, hgt(wc.x, wc.y), wc.y), yaw: rng.range(0.0, 6.28), scale: Vec3::ONE, variant: 0 });
                    cyls.push(CylCollider { x: wc.x, z: wc.y, r: 0.9, top: hgt(wc.x, wc.y) + 2.0, tree: u32::MAX, prop: props.len() as u32 - 1, breakable: false });
                    drop(&mut loose, LooseKind::Bucket, wc + Vec2::new(1.2, 0.3), 0.0, 0);
                }
                let mut s = 8.0;
                while s < len {
                    let (p, t) = road.path.at(s);
                    let c = p - Vec2::new(-t.y, t.x) * 4.3;
                    if clear(c, 0.3, &boxes, &cyls, si) {
                        let y = hgt(c.x, c.y);
                        props.push(PropInst { kind: PropKind::Pole, pos: Vec3::new(c.x, y, c.y), yaw: (-t.y).atan2(t.x), scale: Vec3::ONE, variant: 0 });
                        cyls.push(CylCollider { x: c.x, z: c.y, r: 0.14, top: y + 7.0, tree: u32::MAX, prop: props.len() as u32 - 1, breakable: false });
                    }
                    s += 26.0;
                }
            }
            // the old houses along the main road get their share of clutter too
            let old: Vec<PropInst> = props.iter().filter(|p| p.kind == PropKind::House).take(5).copied().collect();
            for h in old {
                let (fw, rt) = (Vec2::new(h.yaw.sin(), h.yaw.cos()), Vec2::new(h.yaw.cos(), -h.yaw.sin()));
                clutter(&mut loose, &mut rng, Vec2::new(h.pos.x, h.pos.z), fw, rt, h.yaw);
            }
            // machines: a tractor by a barn, old cars in the yards
            let mut parked = 0;
            for h in props.iter().filter(|p| p.kind == PropKind::House).skip(1).step_by(2).copied().collect::<Vec<_>>() {
                let (fw, rt) = (Vec2::new(h.yaw.sin(), h.yaw.cos()), Vec2::new(h.yaw.cos(), -h.yaw.sin()));
                for side in [1.0f32, -1.0] {
                    let c = Vec2::new(h.pos.x, h.pos.z) + rt * side * 8.3 + fw * rng.range(0.5, 2.5);
                    let free = !props.iter().any(|p| matches!(p.kind, PropKind::GardenBed | PropKind::Greenhouse | PropKind::WoodPile | PropKind::Laundry) && (Vec2::new(p.pos.x, p.pos.z) - c).length() < 5.2);
                    if free && clear(c, 2.3, &boxes, &cyls, usize::MAX) {
                        loose.retain(|l| (Vec2::new(l.pos.x, l.pos.z) - c).length() > 2.8);
                        drop(&mut loose, if parked % 3 == 1 { LooseKind::Tractor } else { LooseKind::Car }, c, h.yaw + rng.sf() * 0.25, parked as u8);
                        parked += 1;
                        break;
                    }
                }
            }
            // the chapel at the end of the north street
            {
                let y = hgt(chapel_at.x, chapel_at.y);
                props.push(PropInst { kind: PropKind::Chapel, pos: Vec3::new(chapel_at.x, y, chapel_at.y), yaw: 0.0, scale: Vec3::ONE, variant: 0 });
                boxes.push(BoxCollider { center: Vec3::new(chapel_at.x, y + 3.0, chapel_at.y), half: Vec3::new(2.6, 3.0, 3.4), yaw: 0.0, fragile: false, prop: props.len() - 1 });
                for (dx, dz) in [(-3.6f32, 5.0f32), (3.6, 5.0)] {
                    drop(&mut loose, LooseKind::Bench, chapel_at + Vec2::new(dx, dz), 1.57, 0);
                }
            }
            // no tree may stand inside a building or a garden, or in a gateway
            let gardens: Vec<(Vec2, f32)> = props.iter().filter(|p| matches!(p.kind, PropKind::GardenBed | PropKind::Greenhouse | PropKind::Laundry | PropKind::WoodPile | PropKind::Well)).map(|p| (Vec2::new(p.pos.x, p.pos.z), 4.0)).collect();
            let mut gone = vec![false; trees.len()];
            for (ti, t) in trees.iter().enumerate() {
                let c = Vec2::new(t.pos.x, t.pos.z);
                if street_dist(c.x, c.y) > 34.0 {
                    continue;
                }
                let in_box = boxes.iter().any(|b| {
                    let d = c - Vec2::new(b.center.x, b.center.z);
                    let (sn, cs) = b.yaw.sin_cos();
                    let (lx, lz) = (d.x * cs - d.y * sn, d.x * sn + d.y * cs);
                    b.half.x > 0.0 && lx.abs() < b.half.x + 2.2 && lz.abs() < b.half.z + 2.2
                });
                if in_box || gardens.iter().any(|(g, r)| (*g - c).length() < *r) || loose.iter().any(|l| (Vec2::new(l.pos.x, l.pos.z) - c).length() < 1.0) {
                    gone[ti] = true;
                }
            }
            for (ti, g) in gone.iter().enumerate() {
                if *g {
                    trees[ti].scale = 0.0;
                }
            }
            for cy in cyls.iter_mut() {
                if cy.tree != u32::MAX && gone[cy.tree as usize] {
                    cy.r = 0.0;
                }
            }
            // yards are trodden and scythed: short, thin grass in the village, none under buildings and beds
            for j in 0..HM {
                for i in 0..HM {
                    let q = hm_xy(i, j);
                    let d = street_dist(q.x, q.y);
                    if d < 30.0 {
                        let k = lerp(0.42, 1.0, smoothstep(20.0, 30.0, d));
                        let idx = j * HM + i;
                        aux[idx][2] = (aux[idx][2] as f32 * k) as u8;
                    }
                }
            }
            for p in props.iter() {
                let r = match p.kind {
                    PropKind::House | PropKind::Chapel => 6.8,
                    PropKind::Shed | PropKind::Banya | PropKind::Greenhouse => 4.2,
                    PropKind::GardenBed => 3.9,
                    PropKind::BusStop => 3.6,
                    PropKind::WoodPile | PropKind::Well | PropKind::HayStack => 2.4,
                    PropKind::Pole | PropKind::LampPost | PropKind::Sign => 0.9,
                    _ => continue,
                };
                // how much of the sky the thing itself hides from the ground at its foot
                let shade = match p.kind {
                    PropKind::Pole | PropKind::LampPost | PropKind::Sign | PropKind::GardenBed => 0.82,
                    _ => 0.5,
                };
                let (ci, cj) = (((p.pos.x + HALF) / WORLD * HM as f32) as i32, ((p.pos.z + HALF) / WORLD * HM as f32) as i32);
                let rt = (r / (WORLD / HM as f32)).ceil() as i32 + 2;
                for j in (cj - rt).max(0)..=(cj + rt).min(HM as i32 - 1) {
                    for i in (ci - rt).max(0)..=(ci + rt).min(HM as i32 - 1) {
                        let q = hm_xy(i as usize, j as usize);
                        let d = (q - Vec2::new(p.pos.x, p.pos.z)).length();
                        let k = smoothstep(r - 1.6, r, d);
                        let idx = j as usize * HM + i as usize;
                        aux[idx][2] = (aux[idx][2] as f32 * k) as u8;
                        // contact shade: darkest against the wall, gone a pace or two out
                        aux[idx][1] = (aux[idx][1] as f32 * lerp(shade, 1.0, smoothstep(r - 2.2, r + 0.4, d))) as u8;
                    }
                }
            }
            // nothing loose may sit on a road or inside a wall
            loose.retain(|l| {
                let c = Vec2::new(l.pos.x, l.pos.z);
                bilinear(&main_f.dist, 512, c.x, c.y) > 3.6 && street_f.iter().all(|f| bilinear(&f.dist, 512, c.x, c.y) > 3.0) && !boxes.iter().any(|b| {
                    let d = c - Vec2::new(b.center.x, b.center.z);
                    let (sn, cs) = b.yaw.sin_cos();
                    let (lx, lz) = (d.x * cs - d.y * sn, d.x * sn + d.y * cs);
                    b.half.x > 0.0 && lx.abs() < b.half.x + 0.75 && lz.abs() < b.half.z + 0.75
                })
            });
        }
        // Bridge
        let bridge_yaw = (-bridge_t.y).atan2(bridge_t.x);
        let bridge_pos = Vec3::new(bridge_c.x, bridge_top, bridge_c.y);
        props.push(PropInst { kind: PropKind::Bridge, pos: bridge_pos, yaw: bridge_yaw, scale: Vec3::ONE, variant: 0 });
        overlays.push(Overlay::Deck { c: bridge_c, half: Vec2::new(bridge_half_len, 2.75), yaw: bridge_yaw, top: bridge_top });
        // ---- industrial yard: concrete fence, gate, water tower, garage, slabs, cistern
        {
            let (cx, cz, hx, hz) = (YARD_C.x, YARD_C.y, YARD_H.x, YARD_H.y);
            let mut panel = |x: f32, z: f32, yaw: f32, props: &mut Vec<PropInst>, boxes: &mut Vec<BoxCollider>, rng: &mut Rng| {
                let y = hgt(x, z);
                props.push(PropInst { kind: PropKind::FencePanel, pos: Vec3::new(x, y - 0.05, z), yaw: yaw + rng.sf() * 0.015, scale: Vec3::ONE, variant: rng.int(3) as u8 });
                boxes.push(BoxCollider { center: Vec3::new(x, y + 1.25, z), half: Vec3::new(1.25, 1.3, 0.12), yaw, fragile: false, prop: props.len() - 1 });
            };
            for k in 0..14 {
                let x = cx - hx + 1.25 + k as f32 * 2.5;
                if !(6..=7).contains(&k) {
                    panel(x, cz - hz, 0.0, &mut props, &mut boxes, &mut rng);
                }
                if k != 10 {
                    panel(x, cz + hz, 0.0, &mut props, &mut boxes, &mut rng);
                }
            }
            for k in 0..10 {
                let z = cz - hz + 1.25 + k as f32 * 2.5;
                panel(cx - hx, z, std::f32::consts::FRAC_PI_2, &mut props, &mut boxes, &mut rng);
                panel(cx + hx, z, std::f32::consts::FRAC_PI_2, &mut props, &mut boxes, &mut rng);
            }
            let gz = cz - hz;
            for (x, yaw) in [(cx - 2.5, 1.37f32), (cx + 2.5, 1.77)] {
                props.push(PropInst { kind: PropKind::Gate, pos: Vec3::new(x, hgt(x, gz), gz), yaw, scale: Vec3::ONE, variant: 0 });
                cyls.push(CylCollider { x: x - yaw.cos().signum() * 0.0, z: gz, r: 0.25, top: hgt(x, gz) + 3.0, tree: u32::MAX, prop: u32::MAX, breakable: false });
            }
            for x in [cx - 4.2, cx + 4.2] {
                let z = gz - 1.2;
                props.push(PropInst { kind: PropKind::LampPost, pos: Vec3::new(x, hgt(x, z), z), yaw: std::f32::consts::PI, scale: Vec3::ONE, variant: 0 });
                cyls.push(CylCollider { x, z, r: 0.16, top: hgt(x, z) + 6.0, tree: u32::MAX, prop: props.len() as u32 - 1, breakable: false });
            }
            // slab track from the road through the gate into the yard
            let mut z = gz + 9.0;
            while z > gz - 16.5 {
                for dx in [-0.9f32, 0.9] {
                    let (x, zz) = (cx + dx, z);
                    let top = hgt(x, zz) + 0.07;
                    props.push(PropInst { kind: PropKind::RoadSlab, pos: Vec3::new(x, top, zz), yaw: std::f32::consts::FRAC_PI_2 + rng.sf() * 0.02, scale: Vec3::ONE, variant: 0 });
                    overlays.push(Overlay::Deck { c: Vec2::new(x, zz), half: Vec2::new(1.5, 0.875), yaw: std::f32::consts::FRAC_PI_2, top });
                }
                z -= 3.04;
            }
            let mut solid = |kind: PropKind, x: f32, z: f32, yaw: f32, half: Vec3, variant: u8, props: &mut Vec<PropInst>, boxes: &mut Vec<BoxCollider>| {
                let y = hgt(x, z);
                props.push(PropInst { kind, pos: Vec3::new(x, y, z), yaw, scale: Vec3::ONE, variant });
                boxes.push(BoxCollider { center: Vec3::new(x, y + half.y, z), half, yaw, fragile: false, prop: props.len() - 1 });
            };
            solid(PropKind::Garage, cx - 9.5, cz + 6.5, std::f32::consts::PI, Vec3::new(4.05, 1.7, 2.65), 0, &mut props, &mut boxes);
            solid(PropKind::SlabStack, cx + 2.0, cz + 8.5, 0.08, Vec3::new(1.55, 0.5, 0.92), 0, &mut props, &mut boxes);
            solid(PropKind::SlabStack, cx + 5.8, cz + 9.0, -0.12, Vec3::new(1.55, 0.6, 0.92), 1, &mut props, &mut boxes);
            solid(PropKind::Cistern, cx + 11.0, cz - 6.0, 0.3, Vec3::new(2.4, 1.2, 1.0), 0, &mut props, &mut boxes);
            let (tx, tz) = (cx + 12.5, cz + 6.5);
            props.push(PropInst { kind: PropKind::WaterTower, pos: Vec3::new(tx, hgt(tx, tz), tz), yaw: 0.7, scale: Vec3::ONE, variant: 0 });
            cyls.push(CylCollider { x: tx, z: tz, r: 1.0, top: hgt(tx, tz) + 14.0, tree: u32::MAX, prop: u32::MAX, breakable: false });
            for (dx, dz, v) in [(-3.6f32, 3.4f32, 0u8), (-3.0, 3.9, 1), (-14.5, 3.0, 0)] {
                let (x, z) = (cx + dx, cz + dz);
                props.push(PropInst { kind: PropKind::Barrel, pos: Vec3::new(x, hgt(x, z), z), yaw: 0.0, scale: Vec3::ONE, variant: v });
                cyls.push(CylCollider { x, z, r: 0.35, top: hgt(x, z) + 1.0, tree: u32::MAX, prop: props.len() as u32 - 1, breakable: true });
            }
            // bus shelter on the village road
            {
                let (p, t) = main.path.at(main.ctrl_s[0] + 15.0);
                let nrm = Vec2::new(-t.y, t.x) * -1.0;
                let c = p + nrm * 6.6;
                let yaw = (-nrm.x).atan2(-nrm.y);
                solid(PropKind::BusStop, c.x, c.y, yaw, Vec3::new(2.1, 1.3, 1.0), 0, &mut props, &mut boxes);
            }
        }
        // ---- debris on and beside the forest roads: fallen branches and loose stones
        for road in roads.iter() {
            let total = road.path.length();
            let mut s = 0.0;
            while s < total {
                s += 1.1;
                let (p, t) = road.path.at(s);
                if meadow(p.x, p.y) > 0.5 && (p - Vec2::new(-122.0, 118.0)).length() < 60.0 {
                    continue;
                }
                if bilinear(&rf.dist, HM, p.x, p.y) < 8.0 || (p - bridge_c).length() < 14.0 {
                    continue;
                }
                let nrm = Vec2::new(-t.y, t.x);
                if rng.chance(0.55) {
                    let q = p + nrm * rng.sf() * (road.half_width + 1.8) + t * rng.sf();
                    props.push(PropInst { kind: PropKind::Twig, pos: Vec3::new(q.x, hgt(q.x, q.y) + 0.01, q.y), yaw: rng.range(0.0, 6.28), scale: Vec3::splat(rng.range(0.6, 1.5)), variant: rng.int(3) as u8 });
                    cyls.push(CylCollider { x: q.x, z: q.y, r: 0.3, top: hgt(q.x, q.y) + 0.2, tree: u32::MAX, prop: props.len() as u32 - 1, breakable: true });
                }
                if rng.chance(0.3) {
                    let q = p + nrm * rng.sf() * (road.half_width + 0.8) + t * rng.sf();
                    props.push(PropInst { kind: PropKind::Stones, pos: Vec3::new(q.x, hgt(q.x, q.y), q.y), yaw: rng.range(0.0, 6.28), scale: Vec3::splat(rng.range(0.7, 1.6)), variant: rng.int(3) as u8 });
                }
                // now and then a bigger stone sticks out of the track
                if rng.chance(0.035) {
                    let q = p + nrm * rng.sf() * road.half_width;
                    let sc = rng.range(0.16, 0.3);
                    let rad = Vec3::new(sc * rng.range(0.9, 1.4), sc * 0.7, sc * rng.range(0.9, 1.4));
                    let y = hgt(q.x, q.y);
                    props.push(PropInst { kind: PropKind::Rock, pos: Vec3::new(q.x, y - rad.y * 0.35, q.y), yaw: rng.range(0.0, 6.28), scale: rad, variant: rng.int(3) as u8 });
                    overlays.push(Overlay::Rock { c: Vec3::new(q.x, y - rad.y * 0.35, q.y), r: rad * 0.92 });
                }
            }
        }
        // Logs across / along the old trail and scattered in the forest, stumps, rocks.
        {
            let add_log = |props: &mut Vec<PropInst>, overlays: &mut Vec<Overlay>, c: Vec2, yaw: f32, length: f32, r: f32, sink: f32| {
                let dir = Vec2::new(yaw.cos(), -yaw.sin());
                let a = c - dir * length * 0.5;
                let b = c + dir * length * 0.5;
                let y = hgt(c.x, c.y) + r - sink;
                props.push(PropInst { kind: PropKind::Log, pos: Vec3::new(c.x, y, c.y), yaw, scale: Vec3::new(length, r, r), variant: 0 });
                overlays.push(Overlay::Log { a, b, y, r });
            };
            // Obstacles on the main trail section 10.3..11.5 and on the hill.
            // logs lie on the firm stretches: in deep mud they would simply beach the truck
            for (t, lat, ang, r) in [(9.72f32, 0.3f32, 1.35f32, 0.15f32), (9.95, -0.5, 1.75, 0.17), (10.12, 0.2, 1.5, 0.14), (11.7, 0.0, 1.2, 0.18), (9.5, 0.4, 1.7, 0.15), (7.55, -0.2, 1.45, 0.14)] {
                let i0 = t.floor() as usize;
                let s = lerp(main.ctrl_s[i0], main.ctrl_s[i0 + 1], t.fract());
                let (p, tan) = main.path.at(s);
                let nrm = Vec2::new(-tan.y, tan.x);
                let yaw = (-tan.y).atan2(tan.x) + ang;
                add_log(&mut props, &mut overlays, p + nrm * lat, yaw, 7.5, r, r * 0.5);
            }
            let trail = &roads[1];
            for (s, ang, r) in [(38.0f32, 1.3f32, 0.15f32), (74.0, 1.8, 0.13), (143.0, 1.5, 0.16), (171.0, 1.1, 0.14)] {
                let (p, tan) = trail.path.at(s);
                let yaw = (-tan.y).atan2(tan.x) + ang;
                add_log(&mut props, &mut overlays, p, yaw, 6.0, r, r * 0.4);
            }
            // forest debris
            let mut placed = 0;
            let mut guard = 0;
            while placed < 150 && guard < 6000 {
                guard += 1;
                let x = rng.range(-HALF + 8.0, HALF - 8.0);
                let z = rng.range(-HALF + 8.0, HALF - 8.0);
                if road_dist(x, z) < 4.5 || bilinear(&rf.dist, HM, x, z) < 9.0 || meadow(x, z) > 0.4 {
                    continue;
                }
                let y = hgt(x, z);
                let kind = rng.int(10);
                if kind < 4 {
                    let r = rng.range(0.12, 0.26);
                    add_log(&mut props, &mut overlays, v(x, z), rng.range(0.0, 3.14), rng.range(3.0, 7.5), r, r * 0.4);
                } else if kind < 7 {
                    let sc = rng.range(0.7, 1.4);
                    props.push(PropInst { kind: PropKind::Stump, pos: Vec3::new(x, y, z), yaw: rng.range(0.0, 6.28), scale: Vec3::splat(sc), variant: rng.int(2) as u8 });
                    cyls.push(CylCollider { x, z, r: 0.28 * sc, top: y + 0.6 * sc, tree: u32::MAX, prop: u32::MAX, breakable: false });
                    // wheels and the belly ride up on stumps
                    overlays.push(Overlay::Rock { c: Vec3::new(x, y, z), r: Vec3::new(0.3 * sc, 0.5 * sc, 0.3 * sc) });
                } else {
                    let sc = rng.range(0.5, 1.6);
                    let rad = Vec3::new(sc * rng.range(0.8, 1.3), sc * rng.range(0.5, 0.8), sc * rng.range(0.8, 1.3));
                    props.push(PropInst { kind: PropKind::Rock, pos: Vec3::new(x, y - rad.y * 0.35, z), yaw: rng.range(0.0, 6.28), scale: rad, variant: rng.int(3) as u8 });
                    overlays.push(Overlay::Rock { c: Vec3::new(x, y - rad.y * 0.35, z), r: rad * 0.92 });
                }
                placed += 1;
            }
            // dry-stone walls: round the chapel yard and along the meadow edge of the village road
            {
                let mut wall = |c: Vec2, yaw: f32, props: &mut Vec<PropInst>, boxes: &mut Vec<BoxCollider>, rng: &mut Rng| {
                    if road_dist(c.x, c.y) < 3.2 || boxes.iter().any(|b| b.half.x > 0.0 && (Vec2::new(b.center.x, b.center.z) - c).length() < b.half.x.max(b.half.z) + 2.2) {
                        return;
                    }
                    let y = hgt(c.x, c.y);
                    props.push(PropInst { kind: PropKind::DryWall, pos: Vec3::new(c.x, y, c.y), yaw, scale: Vec3::ONE, variant: rng.int(3) as u8 });
                    boxes.push(BoxCollider { center: Vec3::new(c.x, y + 0.45, c.y), half: Vec3::new(2.0, 0.5, 0.36), yaw, fragile: false, prop: props.len() - 1 });
                };
                // the chapel yard: a rectangle with a gap towards the street
                let cc = v(-165.0, 112.0);
                for k in -3i32..=3 {
                    wall(cc + v(k as f32 * 4.0, -10.0), 0.0, &mut props, &mut boxes, &mut rng);
                    if k.abs() > 0 {
                        wall(cc + v(k as f32 * 4.0, 9.0), 0.0, &mut props, &mut boxes, &mut rng);
                    }
                }
                for k in -2i32..=1 {
                    wall(cc + v(-14.0, k as f32 * 4.0 + 1.5), 1.5708, &mut props, &mut boxes, &mut rng);
                    wall(cc + v(14.0, k as f32 * 4.0 + 1.5), 1.5708, &mut props, &mut boxes, &mut rng);
                }
                // a field wall along the road east of the village, broken where it has fallen
                let mut s = main.ctrl_s[1] - 30.0;
                while s < main.ctrl_s[2] - 8.0 {
                    let (p, t) = main.path.at(s);
                    let nrm = Vec2::new(-t.y, t.x);
                    if fbm2(s / 11.0, 3.0, 1, 911, 0) > -0.25 {
                        wall(p - nrm * 5.6, (-t.y).atan2(t.x), &mut props, &mut boxes, &mut rng);
                    } else if rng.chance(0.7) {
                        // a gap: a few fallen stones
                        let q = p - nrm * (5.6 + rng.sf() * 0.8);
                        let sc = rng.range(0.16, 0.3);
                        props.push(PropInst { kind: PropKind::Rock, pos: Vec3::new(q.x, hgt(q.x, q.y) + sc * 0.2, q.y), yaw: rng.range(0.0, 6.28), scale: Vec3::new(sc * 1.3, sc * 0.8, sc), variant: rng.int(3) as u8 });
                    }
                    s += 4.02;
                }
            }
            // outcrops: a big weathered boulder with smaller ones gathered round it
            for _ in 0..70 {
                let (x, z) = (rng.range(-185.0, 185.0), rng.range(-185.0, 185.0));
                if road_dist(x, z) < 5.5 || bilinear(&rf.dist, HM, x, z) < 9.0 || street_dist(x, z) < 30.0 || box_dist(x, z, YARD_C, YARD_H) < 8.0 {
                    continue;
                }
                let y = hgt(x, z);
                let sc = rng.range(1.0, 2.3);
                let rad = Vec3::new(sc * rng.range(0.9, 1.5), sc * rng.range(0.55, 0.9), sc * rng.range(0.9, 1.4));
                props.push(PropInst { kind: PropKind::Rock, pos: Vec3::new(x, y - rad.y * 0.3, z), yaw: rng.range(0.0, 6.28), scale: rad, variant: rng.int(3) as u8 });
                overlays.push(Overlay::Rock { c: Vec3::new(x, y - rad.y * 0.3, z), r: rad * 0.9 });
                // tall ones stop the truck outright
                if rad.y > 0.9 {
                    cyls.push(CylCollider { x, z, r: rad.x.min(rad.z) * 0.75, top: y + rad.y * 0.6, tree: u32::MAX, prop: u32::MAX, breakable: false });
                }
                for _ in 0..rng.int(4) + 1 {
                    let a = rng.range(0.0, 6.28);
                    let d = rad.x.max(rad.z) * rng.range(0.9, 1.6);
                    let (qx, qz) = (x + a.cos() * d, z + a.sin() * d);
                    if road_dist(qx, qz) < 4.0 {
                        continue;
                    }
                    let s2 = sc * rng.range(0.2, 0.5);
                    let r2 = Vec3::new(s2 * rng.range(0.9, 1.4), s2 * rng.range(0.5, 0.8), s2 * rng.range(0.9, 1.3));
                    let qy = hgt(qx, qz);
                    props.push(PropInst { kind: PropKind::Rock, pos: Vec3::new(qx, qy - r2.y * 0.3, qz), yaw: rng.range(0.0, 6.28), scale: r2, variant: rng.int(3) as u8 });
                    overlays.push(Overlay::Rock { c: Vec3::new(qx, qy - r2.y * 0.3, qz), r: r2 * 0.9 });
                }
            }
            // rocks on the hill climb and in the river
            for k in 0..46 {
                let (x, z, sc);
                if k < 20 {
                    let s = lerp(main.ctrl_s[7], main.ctrl_s[9], rng.f());
                    let (p, tan) = main.path.at(s);
                    let nrm = Vec2::new(-tan.y, tan.x);
                    let side = if rng.chance(0.5) { 1.0 } else { -1.0 };
                    let off = if rng.chance(0.35) { rng.range(0.0, 1.6) } else { rng.range(2.6, 6.5) };
                    let q = p + nrm * side * off;
                    x = q.x;
                    z = q.y;
                    sc = if off < 2.0 { rng.range(0.18, 0.3) } else { rng.range(0.4, 1.3) };
                } else {
                    let s = rng.range(20.0, river_len - 20.0);
                    let (p, tan) = river.at(s);
                    let nrm = Vec2::new(-tan.y, tan.x);
                    let q = p + nrm * rng.range(-5.5, 5.5);
                    if (q - ford_p).length() < 9.0 || (q - bridge_c).length() < 6.0 || (q - ford2_p).length() < 7.0 {
                        continue;
                    }
                    x = q.x;
                    z = q.y;
                    sc = rng.range(0.3, 1.0);
                }
                let y = hgt(x, z);
                let rad = Vec3::new(sc * rng.range(0.9, 1.4), sc * rng.range(0.55, 0.8), sc * rng.range(0.9, 1.4));
                props.push(PropInst { kind: PropKind::Rock, pos: Vec3::new(x, y - rad.y * 0.3, z), yaw: rng.range(0.0, 6.28), scale: rad, variant: rng.int(3) as u8 });
                overlays.push(Overlay::Rock { c: Vec3::new(x, y - rad.y * 0.3, z), r: rad * 0.92 });
            }
        }

        // nothing fenced off that people need to reach: no pickets in front of the bus shelter
        {
            let stops: Vec<Vec2> = props.iter().filter(|p| p.kind == PropKind::BusStop).map(|p| Vec2::new(p.pos.x, p.pos.z)).collect();
            for bx in boxes.iter_mut().filter(|b| b.fragile) {
                if stops.iter().any(|s| (*s - Vec2::new(bx.center.x, bx.center.z)).length() < 6.5) {
                    bx.half = Vec3::ZERO;
                    props[bx.prop].pos.y -= 200.0;
                }
            }
        }
        // ------------------------------------------------------------ spatial grids
        // ------------------------------------------------------------ what people have left about
        let mut lamps: Vec<(Vec3, u32)> = Vec::new();
        {
            let mut jr = Rng::new(31337);
            let gh = |x: f32, z: f32| bilinear(&height, HM, x, z);
            // set one thing down; `pose` 1 lays it on its side, `lift` raises it (for stacking)
            let mut put = |name: &str, x: f32, z: f32, yaw: f32, pose: f32, lift: f32, size: f32, props: &mut Vec<PropInst>, cyls: &mut Vec<CylCollider>, boxes: &mut Vec<BoxCollider>| -> Option<usize> {
                if x.abs() > HALF - 6.0 || z.abs() > HALF - 6.0 {
                    return None;
                }
                let id = junk_id(name);
                let mut h = crate::scan::half(name) * size;
                if pose > 0.5 {
                    h = Vec3::new(h.x, h.z, h.y);
                }
                let y = gh(x, z) + lift + h.y;
                props.push(PropInst { kind: PropKind::Junk, pos: Vec3::new(x, y, z), yaw, scale: Vec3::new(size, pose, 0.0), variant: id });
                let pi = props.len() - 1;
                let (fixed, _) = (JUNK[id as usize].1, 0);
                if matches!(name, "lamp_arm" | "manhole" | "powerbox") {
                    // hung on something, or flush with the road: nothing to run into
                } else if name.starts_with("pole") || name == "lamp_post" {
                    cyls.push(CylCollider { x, z, r: 0.13, top: y + h.y, tree: u32::MAX, prop: pi as u32, breakable: false });
                } else if fixed {
                    boxes.push(BoxCollider { center: Vec3::new(x, y, z), half: h, yaw, fragile: false, prop: pi });
                } else {
                    cyls.push(CylCollider { x, z, r: (h.x.max(h.z) * 0.72).max(0.16), top: y + h.y, tree: u32::MAX, prop: pi as u32, breakable: true });
                }
                Some(pi)
            };
            // is there room here? (nothing else within `r`, and not on the carriageway of the main road)
            let clear = |x: f32, z: f32, r: f32, props: &Vec<PropInst>| -> bool { !props.iter().any(|p| !matches!(p.kind, PropKind::Twig | PropKind::Stones | PropKind::RoadSlab) && (p.pos.x - x).hypot(p.pos.z - z) < r + if matches!(p.kind, PropKind::House | PropKind::Shed | PropKind::Banya | PropKind::Garage | PropKind::Chapel | PropKind::Greenhouse) { 4.0 } else { 0.7 }) };
            let snapshot: Vec<PropInst> = props.clone();
            // ---- the village street: a lamp on every other pole, boxes at the foot of some, iron lamp posts opposite
            let mut k = 0;
            for p in snapshot.iter().filter(|p| p.kind == PropKind::Pole) {
                k += 1;
                let (fx, fz) = (-p.yaw.sin(), -p.yaw.cos()); // towards the road
                if k % 2 == 0 {
                    let (x, z) = (p.pos.x + fx * 0.42, p.pos.z + fz * 0.42);
                    if let Some(pi) = put("lamp_arm", x, z, p.yaw + std::f32::consts::PI, 0.0, 5.0, 1.25, &mut props, &mut cyls, &mut boxes) {
                        // the bulb hangs out over the road; the lamp dies with its pole
                        let pole_cyl = cyls.iter().position(|c| (c.x - p.pos.x).abs() < 0.01 && (c.z - p.pos.z).abs() < 0.01).unwrap_or(0) as u32;
                        lamps.push((props[pi].pos + Vec3::new(fx * 0.3, 0.2, fz * 0.3), pole_cyl));
                    }
                }
                if k % 3 == 1 {
                    put(if k % 2 == 0 { "ubox_1" } else { "ubox_2" }, p.pos.x - fx * 0.75, p.pos.z - fz * 0.75, p.yaw, 0.0, 0.0, 1.0, &mut props, &mut cyls, &mut boxes);
                }
            }
            {
                let main = &roads[0];
                let len = main.path.length();
                let mut s = len - 56.0;
                let mut n = 0;
                while s < len + 140.0 {
                    let (c, t) = main.path.at(s.rem_euclid(len));
                    let nrm = Vec2::new(-t.y, t.x);
                    let q = c - nrm * 5.5;
                    if clear(q.x, q.y, 1.2, &props) {
                        if let Some(pi) = put("lamp_post", q.x, q.y, (-t.y).atan2(t.x) + jr.sf() * 0.4, 0.0, -0.05, 1.3, &mut props, &mut cyls, &mut boxes) {
                            props[pi].scale.z = 0.02 + jr.f() * 0.07;
                            lamps.push((props[pi].pos + Vec3::Y * 1.68, cyls.len() as u32 - 1));
                        }
                        n += 1;
                        // what gathers round a lamp post
                        if n % 2 == 0 {
                            put("trashcan", q.x + t.x * 0.9, q.y + t.y * 0.9, jr.range(0.0, 6.28), 0.0, 0.0, 1.0, &mut props, &mut cyls, &mut boxes);
                        }
                        if n % 3 == 0 {
                            put("bench", q.x - t.x * 1.6 - nrm.x * 0.5, q.y - t.y * 1.6 - nrm.y * 0.5, (-t.y).atan2(t.x), 0.0, 0.0, 1.25, &mut props, &mut cyls, &mut boxes);
                        }
                    }
                    s += 41.0;
                }
            }
            // ---- by the houses and sheds
            for (i, p) in snapshot.iter().enumerate() {
                let fwd = Vec2::new(p.yaw.sin(), p.yaw.cos());
                let right = Vec2::new(p.yaw.cos(), -p.yaw.sin());
                let c = Vec2::new(p.pos.x, p.pos.z);
                let mut drop = |name: &str, at: Vec2, pose: f32, lift: f32, size: f32, jr: &mut Rng, props: &mut Vec<PropInst>, cyls: &mut Vec<CylCollider>, boxes: &mut Vec<BoxCollider>| {
                    let yaw = jr.range(0.0, 6.28);
                    put(name, at.x, at.y, yaw, pose, lift, size, props, cyls, boxes);
                };
                match p.kind {
                    PropKind::House => {
                        // a water butt at the corner, a bucket and a can beside it, a bench under the windows
                        let b = c + right * 3.75 + fwd * 3.5;
                        drop(["barrel_c", "barrel_a", "barrel_b"][i % 3], b, 0.0, 0.0, 1.05, &mut jr, &mut props, &mut cyls, &mut boxes);
                        drop("bucket", b + right * 0.55 + fwd * 0.35, 0.0, 0.0, 1.0, &mut jr, &mut props, &mut cyls, &mut boxes);
                        if i % 2 == 0 {
                            drop("wcan", b - right * 0.7 + fwd * 0.5, 0.0, 0.0, 1.9, &mut jr, &mut props, &mut cyls, &mut boxes);
                        }
                        if i % 3 != 0 {
                            let q = c - right * 1.4 + fwd * 3.62;
                            put("bench", q.x, q.y, p.yaw, 0.0, 0.0, 1.3, &mut props, &mut cyls, &mut boxes);
                        }
                        if i % 4 == 1 {
                            let q = c - right * 5.5 + fwd * 1.0;
                            if clear(q.x, q.y, 2.2, &props) {
                                put("picnic", q.x, q.y, p.yaw + jr.sf() * 0.3, 0.0, 0.0, 0.8, &mut props, &mut cyls, &mut boxes);
                            }
                        }
                    }
                    PropKind::Shed | PropKind::Banya => {
                        // behind and beside a shed: old tyres, a rim, crates, a ladder, sacks
                        let b = c + right * 2.9 + fwd * jr.sf() * 1.2;
                        let stack = 1 + (i % 3);
                        for t in 0..stack {
                            let o = Vec2::new(jr.sf(), jr.sf()) * 0.07;
                            put("tyre", b.x + o.x, b.y + o.y, jr.range(0.0, 6.28), 1.0, t as f32 * 0.168, 1.0, &mut props, &mut cyls, &mut boxes);
                        }
                        if i % 2 == 0 {
                            drop("rim", b + fwd * 0.75, 1.0, 0.0, 1.0, &mut jr, &mut props, &mut cyls, &mut boxes);
                            drop("crate_1", c - right * 2.8 + fwd * 0.6, 0.0, 0.0, 1.0, &mut jr, &mut props, &mut cyls, &mut boxes);
                            drop("crate_2", c - right * 2.9 - fwd * 0.5, 0.0, 0.0, 1.0, &mut jr, &mut props, &mut cyls, &mut boxes);
                        } else {
                            drop("trashbag", c - right * 2.8 + fwd * 0.4, 0.0, 0.0, 1.1, &mut jr, &mut props, &mut cyls, &mut boxes);
                            drop("trashbag", c - right * 3.2 - fwd * 0.2, 0.0, 0.0, 1.0, &mut jr, &mut props, &mut cyls, &mut boxes);
                            drop("jerrycan", c - right * 2.75 - fwd * 0.9, 0.0, 0.0, 1.0, &mut jr, &mut props, &mut cyls, &mut boxes);
                        }
                        if i % 3 == 0 {
                            let q = c + fwd * 2.75;
                            put("ladder", q.x, q.y, p.yaw + 1.5708, 0.0, 0.0, 1.2, &mut props, &mut cyls, &mut boxes);
                        }
                    }
                    PropKind::Garage => {
                        // someone's car, long under its tarpaulin; drums and a stove beside the doors
                        let q = c + right * 5.2 + fwd * 0.5;
                        if clear(q.x, q.y, 2.6, &props) {
                            put("car_tarp", q.x, q.y, p.yaw + 0.12, 0.0, 0.0, 1.0, &mut props, &mut cyls, &mut boxes);
                        }
                        for (j, name) in ["barrel_a", "barrel_b", "barrel_a", "stove"].iter().enumerate() {
                            drop(name, c - right * (4.3 + 0.62 * j as f32) + fwd * (2.2 + jr.sf() * 0.25), 0.0, 0.0, 1.0, &mut jr, &mut props, &mut cyls, &mut boxes);
                        }
                    }
                    PropKind::BusStop => {
                        drop("trashcan", c + right * 2.6 + fwd * 0.4, 0.0, 0.0, 1.0, &mut jr, &mut props, &mut cyls, &mut boxes);
                        drop("trashbag", c + right * 3.1 + fwd * 0.1, 0.0, 0.0, 1.0, &mut jr, &mut props, &mut cyls, &mut boxes);
                    }
                    _ => {}
                }
            }
            // ---- the depot yard: plant, drums, crates, a heap of tyres, sacks of cement, blocks by the gate
            {
                let (cx, cz) = (YARD_C.x, YARD_C.y);
                let mut at = |name: &str, dx: f32, dz: f32, yaw: f32, pose: f32, lift: f32, props: &mut Vec<PropInst>, cyls: &mut Vec<CylCollider>, boxes: &mut Vec<BoxCollider>| {
                    put(name, cx + dx, cz + dz, yaw, pose, lift, 1.0, props, cyls, boxes);
                };
                at("compressor", -12.5, -8.5, 0.3, 0.0, 0.0, &mut props, &mut cyls, &mut boxes);
                at("generator", -10.6, -9.3, 1.9, 0.0, 0.0, &mut props, &mut cyls, &mut boxes);
                at("handtruck", -9.2, -8.2, 0.7, 0.0, 0.0, &mut props, &mut cyls, &mut boxes);
                for j in 0..7 {
                    let (dx, dz) = (-14.5 + (j % 4) as f32 * 0.66 + jr.sf() * 0.05, 4.0 + (j / 4) as f32 * 0.68 + jr.sf() * 0.05);
                    at(["barrel_a", "barrel_b", "barrel_c"][j % 3], dx, dz, jr.range(0.0, 6.28), 0.0, 0.0, &mut props, &mut cyls, &mut boxes);
                }
                at("barrel_a", -12.2, 5.6, 0.4, 1.0, 0.0, &mut props, &mut cyls, &mut boxes);
                for j in 0..3 {
                    at("crate_mil", -6.0 + jr.sf() * 0.06, -9.8 + jr.sf() * 0.06, 0.05 * j as f32, 0.0, j as f32 * 0.31, &mut props, &mut cyls, &mut boxes);
                }
                at("crate_2", -3.8, -9.6, 0.5, 0.0, 0.0, &mut props, &mut cyls, &mut boxes);
                at("crate_1", -4.6, -8.7, 2.1, 0.0, 0.0, &mut props, &mut cyls, &mut boxes);
                // (nobody lines things up: two bottles together, one fallen over, the cans in a huddle)
                at("propane", 0.6, -10.4, 0.3, 0.0, 0.0, &mut props, &mut cyls, &mut boxes);
                at("propane", 1.02, -10.2, 2.1, 0.0, 0.0, &mut props, &mut cyls, &mut boxes);
                at("propane", 2.3, -9.6, 0.9, 1.0, 0.0, &mut props, &mut cyls, &mut boxes);
                for j in 0..3 {
                    at("jerrycan", -1.6 + j as f32 * 0.27 + jr.sf() * 0.06, -10.3 + jr.sf() * 0.15, jr.range(0.0, 6.28), 0.0, 0.0, &mut props, &mut cyls, &mut boxes);
                }
                // the tyre heap: a ring of stacks, some toppled
                for j in 0..11 {
                    let a = j as f32 * 0.9;
                    let (dx, dz) = (13.0 + a.cos() * (0.5 + 0.12 * j as f32), 8.0 + a.sin() * (0.45 + 0.1 * j as f32));
                    for t in 0..1 + (j % 3) {
                        at("tyre", dx + jr.sf() * 0.05, dz + jr.sf() * 0.05, jr.range(0.0, 6.28), 1.0, t as f32 * 0.168, &mut props, &mut cyls, &mut boxes);
                    }
                }
                at("rim", 11.4, 9.9, 0.3, 1.0, 0.0, &mut props, &mut cyls, &mut boxes);
                at("rim", 14.9, 6.4, 1.3, 1.0, 0.0, &mut props, &mut cyls, &mut boxes);
                for j in 0..8 {
                    at("cement", 8.2 + (j % 2) as f32 * 0.5, -10.0 + ((j / 2) % 2) as f32 * 0.74, 0.03 * j as f32, 0.0, (j / 4) as f32 * 0.19, &mut props, &mut cyls, &mut boxes);
                }
                at("trashcan", 15.6, -10.6, 0.0, 0.0, 0.0, &mut props, &mut cyls, &mut boxes);
                at("ubox_2", -16.4, 0.0, 1.5708, 0.0, 0.0, &mut props, &mut cyls, &mut boxes);
                at("manhole", 3.0, 2.0, 0.4, 0.0, 0.0, &mut props, &mut cyls, &mut boxes);
                // what thirty years push up against the walls: drifts of tyres, drums, sacks, crates, rubbish
                let names = ["tyre", "tyre", "barrel_a", "barrel_b", "barrel_c", "crate_1", "crate_2", "trashbag", "trashbag", "cement", "rim", "jerrycan", "propane", "bucket", "stove"];
                for wall in 0..4 {
                    let run = if wall < 2 { YARD_H.x } else { YARD_H.y } - 1.6;
                    let mut t = -run;
                    while t < run {
                        t += jr.range(0.7, 2.6);
                        // (the gate, and the corner where the tank stands, stay clear)
                        let inset = jr.range(0.75, 1.9);
                        let (dx, dz) = match wall {
                            0 => (t, -YARD_H.y + inset),
                            1 => (t, YARD_H.y - inset),
                            2 => (-YARD_H.x + inset, t),
                            _ => (YARD_H.x - inset, t),
                        };
                        if (wall == 0 && dx.abs() < 4.5) || !clear(cx + dx, cz + dz, 0.55, &props) {
                            continue;
                        }
                        let name = names[jr.int(names.len() as u32) as usize];
                        let lying = matches!(name, "tyre" | "rim") || (name.starts_with("barrel") && jr.chance(0.3));
                        at(name, dx, dz, jr.range(0.0, 6.28), if lying { 1.0 } else { 0.0 }, -0.02, &mut props, &mut cyls, &mut boxes);
                        if name == "tyre" && jr.chance(0.5) {
                            at("tyre", dx + jr.sf() * 0.1, dz + jr.sf() * 0.1, jr.range(0.0, 6.28), 1.0, 0.15, &mut props, &mut cyls, &mut boxes);
                        }
                    }
                }
                // blocks dragged aside at the gate (the gate is in the north wall, towards the road)
                for j in 0..5 {
                    let dx = -4.5 + j as f32 * 1.7 + jr.sf() * 0.2;
                    if dx.abs() > 2.6 {
                        at(if j % 2 == 0 { "barrier_1" } else { "barrier_2" }, dx, -YARD_H.y - 2.3 + jr.sf() * 0.3, jr.sf() * 0.25, 0.0, -0.03, &mut props, &mut cyls, &mut boxes);
                    }
                }
            }
            // ---- along the roads out of the village: a block pushed onto the verge, a tyre, a drum in the ditch
            for (ri, road) in roads.iter().enumerate() {
                let len = road.path.length();
                let mut s = 35.0 + ri as f32 * 17.0;
                while s < len - 20.0 {
                    let (c, t) = road.path.at(s);
                    let nrm = Vec2::new(-t.y, t.x) * if jr.chance(0.5) { 1.0 } else { -1.0 };
                    let q = c + nrm * (road.half_width + jr.range(1.6, 3.2));
                    if clear(q.x, q.y, 6.0, &props) && water_rel[((q.y + HALF) / WORLD * HM as f32) as usize * HM + ((q.x + HALF) / WORLD * HM as f32) as usize] < -0.15 {
                        let yaw = (-t.y).atan2(t.x) + jr.sf() * 0.5;
                        match jr.int(6) {
                            0 => {
                                put("barrier_1", q.x, q.y, yaw, 0.0, -0.06, 1.0, &mut props, &mut cyls, &mut boxes);
                            }
                            1 => {
                                put("barrier_2", q.x, q.y, yaw, 0.0, -0.05, 1.0, &mut props, &mut cyls, &mut boxes);
                                put("barrier_2", q.x + t.x * 1.9, q.y + t.y * 1.9, yaw + 0.2, 0.0, -0.05, 1.0, &mut props, &mut cyls, &mut boxes);
                            }
                            2 | 3 => {
                                put("tyre", q.x, q.y, yaw, 1.0, -0.03, 1.0, &mut props, &mut cyls, &mut boxes);
                                if jr.chance(0.5) {
                                    put("tyre", q.x + 0.5, q.y + 0.3, yaw, 1.0, -0.03, 1.0, &mut props, &mut cyls, &mut boxes);
                                }
                            }
                            4 => {
                                put("barrel_b", q.x, q.y, yaw, 1.0, -0.04, 1.0, &mut props, &mut cyls, &mut boxes);
                            }
                            _ => {
                                put("crate_1", q.x, q.y, yaw, 0.0, -0.03, 1.0, &mut props, &mut cyls, &mut boxes);
                            }
                        }
                    }
                    s += jr.range(55.0, 95.0);
                }
            }
        }
        crate::town::populate(&mut town, &height, &mut props, &mut boxes, &mut cyls, &mut overlays, &mut lamps, &mut loose);
        let mut overlay_grid = vec![Vec::new(); GRID_N * GRID_N];
        for (k, o) in overlays.iter().enumerate() {
            let (lo, hi) = match *o {
                Overlay::Deck { c, half, .. } | Overlay::Ramp { c, half, .. } => {
                    let r = half.length();
                    (c - Vec2::splat(r), c + Vec2::splat(r))
                }
                Overlay::Log { a, b, r, .. } => (a.min(b) - Vec2::splat(r), a.max(b) + Vec2::splat(r)),
                Overlay::Rock { c, r } => (Vec2::new(c.x - r.x.max(r.z), c.z - r.x.max(r.z)), Vec2::new(c.x + r.x.max(r.z), c.z + r.x.max(r.z))),
            };
            let i0 = (((lo.x + HALF) / GRID_CELL).floor() as i32).clamp(0, GRID_N as i32 - 1);
            let i1 = (((hi.x + HALF) / GRID_CELL).floor() as i32).clamp(0, GRID_N as i32 - 1);
            let j0 = (((lo.y + HALF) / GRID_CELL).floor() as i32).clamp(0, GRID_N as i32 - 1);
            let j1 = (((hi.y + HALF) / GRID_CELL).floor() as i32).clamp(0, GRID_N as i32 - 1);
            for j in j0..=j1 {
                for i in i0..=i1 {
                    overlay_grid[j as usize * GRID_N + i as usize].push(k as u16);
                }
            }
        }
        let mut cyl_grid = vec![Vec::new(); GRID_N * GRID_N];
        for (k, c) in cyls.iter().enumerate() {
            let i0 = (((c.x - c.r + HALF) / GRID_CELL).floor() as i32).clamp(0, GRID_N as i32 - 1);
            let i1 = (((c.x + c.r + HALF) / GRID_CELL).floor() as i32).clamp(0, GRID_N as i32 - 1);
            let j0 = (((c.z - c.r + HALF) / GRID_CELL).floor() as i32).clamp(0, GRID_N as i32 - 1);
            let j1 = (((c.z + c.r + HALF) / GRID_CELL).floor() as i32).clamp(0, GRID_N as i32 - 1);
            for j in j0..=j1 {
                for i in i0..=i1 {
                    cyl_grid[j as usize * GRID_N + i as usize].push(k as u32);
                }
            }
        }

        // spawn: at the western end of the town's street, heading east down it
        // (DIRT_SPAWN=village starts on the village road as before)
        let (sp, spawn_yaw) = if std::env::var("DIRT_SPAWN").map_or(false, |v| v == "village") {
            let (sp, st) = roads[0].path.at(roads[0].ctrl_s[0] + 6.0);
            (sp, (-st.y).atan2(st.x))
        } else {
            town.spawn
        };
        let spawn = Vec3::new(sp.x, bilinear(&height, HM, sp.x, sp.y) + 1.9, sp.y);
        eprintln!("world: {} trees, {} props, generated in {:.2}s", trees.len(), props.len(), t0.elapsed().as_secs_f32());
        if std::env::var("DIRT_STATS").is_ok() {
            // which kinds of thing stand in the world without anything to run into
            let mut tally: std::collections::BTreeMap<String, (u32, u32)> = Default::default();
            for (i, p) in props.iter().enumerate() {
                let near = cyls.iter().any(|c| c.prop == i as u32 || ((c.x - p.pos.x).powi(2) + (c.z - p.pos.z).powi(2)).sqrt() < 0.8) || boxes.iter().any(|b| b.prop == i || (b.center - p.pos).length() < 1.2);
                let e = tally.entry(format!("{:?}", p.kind)).or_default();
                e.0 += 1;
                if near {
                    e.1 += 1;
                }
            }
            eprintln!("props (count, with a collider): {tally:?}");
            for kind in [PropKind::Fence, PropKind::Junk, PropKind::Twig] {
                if let Some(p) = props.iter().find(|p| p.kind == kind && (p.pos.x + 112.0).abs() < 60.0) {
                    eprintln!("first {:?} near the start: pos {:.1} {:.1} yaw {:.2} variant {}", kind, p.pos.x, p.pos.z, p.yaw, p.variant);
                }
            }
        }
        World {
            height,
            splat,
            aux,
            detail,
            loose,
            lamps,
            rain_wet: 0.0,
            water_rise: 0.0,
            water_rel,
            mud_depth,
            flow,
            roads,
            river,
            trees,
            props,
            cyls,
            boxes,
            overlays,
            overlay_grid,
            cyl_grid,
            spawn,
            spawn_yaw,
            bridge_pos,
            bridge_yaw,
            town,
        }
    }

    #[inline]
    pub fn base_h(&self, x: f32, z: f32) -> f32 {
        bilinear(&self.height, HM, x, z)
    }
    #[inline]
    pub fn splat_at(&self, x: f32, z: f32) -> [f32; 4] {
        bilinear4(&self.splat, SM, x, z)
    }
    #[inline]
    pub fn aux_at(&self, x: f32, z: f32) -> [f32; 4] {
        bilinear4(&self.aux, HM, x, z)
    }
    /// Ground detail: dried mud, track / crown, leaf litter, moss.
    #[inline]
    pub fn detail_at(&self, x: f32, z: f32) -> [f32; 4] {
        bilinear4(&self.detail, SM, x, z)
    }
    #[inline]
    pub fn water_level(&self, x: f32, z: f32) -> f32 {
        self.base_h(x, z) + bilinear(&self.water_rel, HM, x, z) + self.water_rise
    }
    #[inline]
    pub fn mud_depth_at(&self, x: f32, z: f32) -> f32 {
        bilinear(&self.mud_depth, HM, x, z)
    }
    pub fn flow_at(&self, x: f32, z: f32) -> Vec2 {
        let i = (((x + HALF) / WORLD * HM as f32) as usize).min(HM - 1);
        let j = (((z + HALF) / WORLD * HM as f32) as usize).min(HM - 1);
        let f = self.flow[j * HM + i];
        Vec2::new(f[0], f[1])
    }

    /// Height of solid things lying on the terrain (bridge deck, logs, rocks) at a point.
    pub fn overlay_height(&self, x: f32, z: f32) -> Option<f32> {
        let i = ((x + HALF) / GRID_CELL).floor() as i32;
        let j = ((z + HALF) / GRID_CELL).floor() as i32;
        if i < 0 || j < 0 || i >= GRID_N as i32 || j >= GRID_N as i32 {
            return None;
        }
        let mut best: Option<f32> = None;
        let p = Vec2::new(x, z);
        for &k in &self.overlay_grid[j as usize * GRID_N + i as usize] {
            let h = match self.overlays[k as usize] {
                Overlay::Deck { c, half, yaw, top } => {
                    let d = p - c;
                    let (s, co) = yaw.sin_cos();
                    // local x axis = (cos, -sin) in xz
                    let lx = d.x * co - d.y * s;
                    let lz = d.x * s + d.y * co;
                    if lx.abs() <= half.x && lz.abs() <= half.y {
                        Some(top)
                    } else {
                        None
                    }
                }
                Overlay::Ramp { c, half, yaw, top, slope } => {
                    let d = p - c;
                    let (s, co) = yaw.sin_cos();
                    let lx = d.x * co - d.y * s;
                    let lz = d.x * s + d.y * co;
                    if lx.abs() <= half.x && lz.abs() <= half.y {
                        Some(top + slope * lx)
                    } else {
                        None
                    }
                }
                Overlay::Log { a, b, y, r } => {
                    let (d, _) = seg_dist(p, a, b);
                    if d < r {
                        Some(y + (r * r - d * d).sqrt())
                    } else {
                        None
                    }
                }
                Overlay::Rock { c, r } => {
                    let dx = (x - c.x) / r.x;
                    let dz = (z - c.z) / r.z;
                    let q = dx * dx + dz * dz;
                    if q < 1.0 {
                        Some(c.y + r.y * (1.0 - q).sqrt())
                    } else {
                        None
                    }
                }
            };
            if let Some(h) = h {
                best = Some(best.map_or(h, |b: f32| b.max(h)));
            }
        }
        best
    }

    pub fn cyls_near_idx(&self, x: f32, z: f32, mut f: impl FnMut(usize, &CylCollider)) {
        let i = ((x + HALF) / GRID_CELL).floor() as i32;
        let j = ((z + HALF) / GRID_CELL).floor() as i32;
        for dj in -1..=1 {
            for di in -1..=1 {
                let (ii, jj) = (i + di, j + dj);
                if ii < 0 || jj < 0 || ii >= GRID_N as i32 || jj >= GRID_N as i32 {
                    continue;
                }
                for &k in &self.cyl_grid[jj as usize * GRID_N + ii as usize] {
                    f(k as usize, &self.cyls[k as usize]);
                }
            }
        }
    }

    pub fn cyls_near(&self, x: f32, z: f32, mut f: impl FnMut(&CylCollider)) {
        let i = ((x + HALF) / GRID_CELL).floor() as i32;
        let j = ((z + HALF) / GRID_CELL).floor() as i32;
        for dj in -1..=1 {
            for di in -1..=1 {
                let (ii, jj) = (i + di, j + dj);
                if ii < 0 || jj < 0 || ii >= GRID_N as i32 || jj >= GRID_N as i32 {
                    continue;
                }
                for &k in &self.cyl_grid[jj as usize * GRID_N + ii as usize] {
                    f(&self.cyls[k as usize]);
                }
            }
        }
    }
}

/// Run `f(row_index, row_slice)` over rows of a square image in parallel.
pub fn par_rows<T: Send>(data: &mut [T], n: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let threads = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(4).min(16);
    let rows_per = (n + threads - 1) / threads;
    std::thread::scope(|s| {
        for (ci, chunk) in data.chunks_mut(rows_per * n).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (r, row) in chunk.chunks_mut(n).enumerate() {
                    f(ci * rows_per + r, row);
                }
            });
        }
    });
}

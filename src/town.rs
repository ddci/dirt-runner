//! The town: a late-Soviet settlement north of the main road. Its plan, the ground it stands on and
//! everything that is set down in it. The models are in town_bld.rs, the street meshes in town_mesh.rs.
use crate::util::*;
use crate::world::*;
use glam::{Vec2, Vec3};
use std::f32::consts::{FRAC_PI_2, PI};

// ---- models of `PropKind::Town` (the prop's `variant`)
pub const T_KHR: u8 = 0;
pub const T_HOUSE_A: u8 = 1;
pub const T_HOUSE_B: u8 = 2;
pub const T_HOUSE_C: u8 = 3;
pub const T_SHOP: u8 = 4;
pub const T_GARAGE: u8 = 5; // three of them
pub const T_BOILER: u8 = 8;
pub const T_CHIMNEY: u8 = 9;
pub const T_KIOSK: u8 = 10;
pub const T_SIGN: u8 = 11; // four of them
pub const T_BOARD: u8 = 15;
pub const T_RUBBLE: u8 = 16; // three of them
pub const T_SWING: u8 = 19;
pub const T_CLOTHES: u8 = 20;
pub const T_SANDBOX: u8 = 21;
pub const T_BINS: u8 = 22;
pub const T_CARPET: u8 = 23;
pub const T_URN: u8 = 24;
pub const T_SUBST: u8 = 25;
pub const T_COUNT: usize = 26;

// half extents of the buildings (x along the front, y half the height of the walls, z half the depth)
pub const KHR_HALF: Vec3 = Vec3::new(24.0, 7.75, 5.8);
pub const HOUSE_A_HALF: Vec3 = Vec3::new(11.0, 3.55, 5.0);
pub const HOUSE_B_HALF: Vec3 = Vec3::new(12.6, 3.55, 5.2);
pub const HOUSE_C_HALF: Vec3 = Vec3::new(10.0, 3.55, 4.8);
pub const SHOP_HALF: Vec3 = Vec3::new(6.6, 2.1, 4.0);
pub const GARAGE_HALF: Vec3 = Vec3::new(1.8, 1.3, 3.0);
pub const BOILER_HALF: Vec3 = Vec3::new(7.5, 3.1, 5.0);
pub const KIOSK_HALF: Vec3 = Vec3::new(1.7, 1.35, 1.25);
pub const SUBST_HALF: Vec3 = Vec3::new(2.2, 1.6, 1.7);

/// Things on posts never stand quite straight.
pub fn leans(model: u8) -> bool {
    (T_SIGN..T_SIGN + 4).contains(&model) || matches!(model, T_BOARD | T_SWING | T_CLOTHES | T_CARPET)
}

/// How far the kerb stands above the carriageway, and how wide the slab pavement behind it is.
pub const KERB_H: f32 = 0.13;
pub const KERB_W: f32 = 0.16;
pub const PAVE_W: f32 = 2.0;
/// The asphalt lies this far above the ground it is drawn over.
pub const ASPHALT_LIFT: f32 = 0.022;

pub struct Street {
    pub path: Path,
    pub half: f32,
    /// stretch (arc length) with a kerb and a slab pavement on the left (+normal) side
    pub pave: (f32, f32),
    /// stretches with a kerb only, on the right side
    pub kerb_r: Vec<(f32, f32)>,
    /// the asphalt breaks up towards these ends, and the bed gives way to what was there before
    pub ragged: [bool; 2],
    /// drawn from this arc length on (what lies before it is inside another street)
    pub s0: f32,
}

impl Street {
    /// Arc length and signed offset (left positive) of the point of the street nearest to `p`.
    pub fn locate(&self, p: Vec2) -> (f32, f32) {
        let mut best = (1e9f32, 0.0f32, 1.0f32);
        for k in 0..self.path.pts.len() - 1 {
            let (a, b) = (self.path.pts[k], self.path.pts[k + 1]);
            let (d, t) = seg_dist(p, a, b);
            if d < best.0 {
                let dir = b - a;
                best = (d, self.path.dist[k] + t * dir.length(), if dir.perp_dot(p - a) >= 0.0 { 1.0 } else { -1.0 });
            }
        }
        (best.1, best.0 * best.2)
    }
    /// A point beside the street: `t` metres to the left of the centre line at arc length `s`.
    pub fn beside(&self, s: f32, t: f32) -> (Vec2, Vec2) {
        let (p, tan) = self.path.at(s);
        (p + Vec2::new(-tan.y, tan.x) * t, tan)
    }
}

pub struct Bld {
    pub model: u8,
    pub c: Vec2,
    pub yaw: f32,
    pub half: Vec3,
    /// more things to run into, in the building's own coordinates (centre, half extents)
    pub extra: Vec<(Vec3, Vec3)>,
    /// where the service wire is fixed (own coordinates)
    pub bracket: Option<Vec3>,
}

/// A hole in the asphalt.
pub struct Hole {
    pub c: Vec2,
    pub dir: Vec2,
    pub r: Vec2,
    pub depth: f32,
}

/// A stretch of kerb and pavement that wheels climb onto: a rectangle that rises along its length.
#[derive(Clone, Copy)]
pub struct DeckSeg {
    pub c: Vec2,
    pub half: Vec2,
    pub yaw: f32,
    pub top: f32,
    pub slope: f32,
    /// 0 = kerb with pavement behind it, 1 = a kerb alone
    pub kind: u8,
}

pub struct Plan {
    pub streets: Vec<Street>,
    pub blds: Vec<Bld>,
    pub holes: Vec<Hole>,
    /// dirt driveways: centre line and half width
    pub tracks: Vec<(Vec<Vec2>, f32)>,
    /// the heating main, as laid out on the ground
    pub pipe: Vec<Vec2>,
    /// along the pipe: where it rises over a roadway (from, to)
    pub arch: (f32, f32),
    pub trees: Vec<(Vec2, Species, f32)>,
    pub decks: Vec<DeckSeg>,
    pub spawn: (Vec2, f32),
}

fn v(x: f32, z: f32) -> Vec2 {
    Vec2::new(x, z)
}

fn s_near(path: &Path, p: Vec2) -> f32 {
    let mut best = (1e9, 0.0);
    for (i, q) in path.pts.iter().enumerate() {
        let d = (*q - p).length();
        if d < best.0 {
            best = (d, path.dist[i]);
        }
    }
    best.1
}

/// Distance to the built-up block (negative inside it).
pub fn sd(x: f32, z: f32) -> f32 {
    let bd = |c: Vec2, h: Vec2| -> f32 {
        let q = Vec2::new((x - c.x).abs() - h.x, (z - c.y).abs() - h.y);
        q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
    };
    // the streets and yards; the boiler yard; the garages by the western street
    bd(v(44.0, 149.5), v(55.0, 25.0)).min(bd(v(81.0, 130.0), v(15.0, 13.0))).min(bd(v(-9.0, 136.0), v(5.5, 14.0))) - 2.0
}

pub fn plan() -> Plan {
    // one street in the shape of a U: off the main road, north past the depot, east through the town, and back south
    let main = Path::from_control(
        &[
            v(-22.0, 112.0), v(-21.6, 122.0), v(-20.5, 134.0), v(-19.0, 146.0), v(-15.0, 154.0), v(-7.0, 157.6), v(6.0, 158.2), v(30.0, 158.0), v(55.0, 157.8),
            v(80.0, 158.2), v(94.0, 157.6), v(101.5, 153.8), v(104.5, 145.0), v(104.0, 132.0), v(100.5, 118.0), v(93.0, 108.0), v(88.0, 103.0),
        ],
        false,
        1.0,
    );
    let side = Path::from_control(&[v(62.0, 157.9), v(62.2, 150.0), v(61.8, 140.0), v(62.0, 131.0), v(62.0, 125.5)], false, 1.0);
    let pave = (s_near(&main, v(-5.0, 157.9)), s_near(&main, v(93.5, 157.6)));
    let kerb_r = vec![(s_near(&main, v(1.5, 158.0)), s_near(&main, v(56.5, 157.8))), (s_near(&main, v(67.5, 158.0)), s_near(&main, v(91.0, 157.8)))];
    let (sp, st) = main.at(s_near(&main, v(17.0, 158.0)));
    let spawn = (sp - Vec2::new(-st.y, st.x) * 0.6, (-st.y).atan2(st.x));
    let streets = vec![Street { path: main, half: 3.3, pave, kerb_r, ragged: [true, true], s0: 0.0 }, Street { path: side, half: 2.7, pave: (0.0, 0.0), kerb_r: vec![], ragged: [false, true], s0: 3.0 }];

    let mut blds = Vec::new();
    let mut bld = |model: u8, c: Vec2, yaw: f32, half: Vec3, extra: Vec<(Vec3, Vec3)>, bracket: Option<Vec3>| blds.push(Bld { model, c, yaw, half, extra, bracket });
    // north of the street: the shop and two two-storey houses, their fronts to the south
    bld(T_SHOP, v(3.5, 169.4), PI, SHOP_HALF, vec![(Vec3::new(-1.2, 0.3, SHOP_HALF.z + 1.0), Vec3::new(3.3, 0.3, 1.0))], Some(Vec3::new(SHOP_HALF.x, 3.6, 1.0)));
    bld(T_HOUSE_A, v(27.5, 170.4), PI + 0.015, HOUSE_A_HALF, vec![(Vec3::new(0.0, 0.3, HOUSE_A_HALF.z + 0.8), Vec3::new(1.5, 0.3, 0.8))], Some(Vec3::new(-HOUSE_A_HALF.x, 6.6, 2.0)));
    bld(T_HOUSE_B, v(56.5, 170.6), PI - 0.02, HOUSE_B_HALF, vec![(Vec3::new(-6.3, 0.3, HOUSE_B_HALF.z + 0.8), Vec3::new(1.4, 0.3, 0.8)), (Vec3::new(6.3, 0.3, HOUSE_B_HALF.z + 0.8), Vec3::new(1.4, 0.3, 0.8))], Some(Vec3::new(HOUSE_B_HALF.x, 6.6, 2.0)));
    bld(T_KIOSK, v(88.0, 165.6), PI + 0.05, KIOSK_HALF, vec![], None);
    // south of it: the five-storey block (entrances to the yard), another house, the boiler house
    let porches = [-16.0f32, 0.0, 16.0].iter().map(|x| (Vec3::new(*x, 0.35, KHR_HALF.z + 1.1), Vec3::new(1.6, 0.35, 1.1))).collect();
    bld(T_KHR, v(28.0, 144.2), PI, KHR_HALF, porches, Some(Vec3::new(-KHR_HALF.x, 14.6, -3.0)));
    bld(T_HOUSE_C, v(80.5, 147.0), 0.012, HOUSE_C_HALF, vec![(Vec3::new(0.0, 0.3, HOUSE_C_HALF.z + 0.8), Vec3::new(1.5, 0.3, 0.8))], Some(Vec3::new(-HOUSE_C_HALF.x, 6.6, 2.5)));
    bld(T_BOILER, v(80.0, 129.5), -FRAC_PI_2, BOILER_HALF, vec![], None);
    bld(T_SUBST, v(53.5, 123.6), 0.04, SUBST_HALF, vec![], None);
    // the garages: a row with its doors to the western street
    for i in 0..6 {
        let z = 126.0 + i as f32 * 3.66;
        bld(T_GARAGE + (i * 2 % 3) as u8, v(-9.5 + [0.0f32, 0.12, -0.08, 0.05, 0.2, -0.05][i], z), -FRAC_PI_2 + [0.0f32, 0.012, -0.01, 0.0, 0.02, -0.012][i], GARAGE_HALF, vec![], None);
    }

    // holes in the asphalt: more of them, and bigger, away from the middle of the town
    let mut holes = Vec::new();
    let mut rng = Rng::new(52017);
    for (si, st) in streets.iter().enumerate() {
        let len = st.path.length();
        let mut s = st.s0 + 5.0;
        while s < len - 3.0 {
            let edge = (s.min(len - s) / 45.0).min(1.0);
            let near_spawn = si == 0 && (st.path.at(s).0 - spawn.0).length() < 9.0;
            if !near_spawn {
                // in the wheel paths, on the crown, or eating in from the edge
                let t = match rng.int(5) {
                    0 | 1 => 1.25 * if rng.chance(0.5) { 1.0 } else { -1.0 } + rng.sf() * 0.3,
                    2 => rng.sf() * 0.5,
                    _ => (st.half - rng.range(0.2, 0.9)) * if rng.chance(0.5) { 1.0 } else { -1.0 },
                };
                let (c, tan) = st.beside(s, t);
                let big = rng.f() > 0.35 + 0.5 * edge;
                let r = if big { Vec2::new(rng.range(0.7, 1.5), rng.range(0.45, 0.8)) } else { Vec2::new(rng.range(0.3, 0.75), rng.range(0.22, 0.45)) };
                let a = rng.sf() * 0.6;
                holes.push(Hole { c, dir: Vec2::new(tan.x * a.cos() - tan.y * a.sin(), tan.x * a.sin() + tan.y * a.cos()), r, depth: rng.range(0.05, 0.085) + if big { 0.035 } else { 0.0 } });
                // potholes come in families
                if rng.chance(0.4) {
                    let c2 = c + tan * rng.range(0.9, 1.8) + Vec2::new(rng.sf(), rng.sf()) * 0.4;
                    holes.push(Hole { c: c2, dir: tan, r: Vec2::new(rng.range(0.25, 0.5), rng.range(0.2, 0.35)), depth: rng.range(0.04, 0.07) });
                }
            }
            s += rng.range(4.0, 9.0) * (0.55 + 0.9 * edge);
        }
    }

    // the yard road behind the big block, out to the street past its western end; the way to the boiler house
    let tracks = vec![
        (vec![v(59.6, 133.4), v(44.0, 133.8), v(24.0, 133.4), v(6.0, 133.9), v(-0.5, 137.5), v(-2.4, 146.0), v(-2.8, 154.6)], 2.1),
        (vec![v(62.0, 126.5), v(69.0, 126.0), v(74.5, 127.5)], 2.6),
        (vec![v(-17.5, 125.0), v(-14.6, 126.0), v(-14.4, 146.0), v(-16.5, 147.0)], 2.7),
    ];
    // the heating main: out of the boiler house, north beside the lane, over it on an arch, then west along the street
    let pipe = vec![v(74.9, 133.6), v(66.9, 133.6), v(66.9, 151.3), v(6.5, 151.3)];
    let arch = (8.0 + 17.7 + 0.9, 8.0 + 17.7 + 10.6);

    let mut trees = Vec::new();
    for (x, z, sp, sc) in [
        (41.3f32, 167.0f32, Species::Birch, 1.05f32), (42.6, 172.5, Species::Aspen, 0.95), (-6.5, 166.0, Species::Birch, 0.9), (72.8, 166.4, Species::Birch, 1.1), (75.5, 172.0, Species::Aspen, 1.0),
        (94.0, 167.5, Species::Birch, 0.95), (11.5, 127.0, Species::Birch, 1.1), (23.0, 125.2, Species::Aspen, 1.0), (31.5, 126.4, Species::Birch, 0.9), (45.5, 125.4, Species::Birch, 1.05),
        (57.0, 138.6, Species::Aspen, 0.9), (70.2, 140.6, Species::Birch, 0.85), (96.5, 150.5, Species::Aspen, 1.0), (97.0, 141.5, Species::Birch, 0.95), (1.5, 142.5, Species::Birch, 1.0),
        (-3.5, 125.5, Species::Aspen, 1.0), (60.0, 121.5, Species::Birch, 1.0), (13.0, 176.5, Species::Aspen, 1.0),
    ] {
        trees.push((v(x, z), sp, sc));
    }
    for (x, z, sp) in [
        (8.0f32, 137.4f32, Species::Bush), (16.5, 137.5, Species::Rowan), (23.5, 137.4, Species::Bush), (32.5, 137.5, Species::Bush), (40.0, 137.4, Species::Rowan), (48.2, 137.5, Species::Bush),
        (17.5, 164.4, Species::Bush), (33.0, 164.5, Species::Rowan), (47.0, 164.6, Species::Bush), (64.0, 164.6, Species::Bush), (92.5, 163.9, Species::Rowan), (-11.0, 164.0, Species::Bush),
        (68.5, 153.6, Species::Bush), (93.0, 153.2, Species::Bush), (14.0, 124.0, Species::Bush), (38.0, 124.4, Species::Rowan), (50.5, 129.0, Species::Bush), (-4.5, 149.5, Species::Bush),
        (72.0, 119.8, Species::Bush), (90.0, 120.0, Species::Bush), (-14.5, 149.8, Species::Bush), (99.0, 160.5, Species::Bush),
    ] {
        trees.push((v(x, z), sp, 1.0 + 0.25 * ((x * 1.7 + z).sin())));
    }
    Plan { streets, blds, holes, tracks, pipe, arch, trees, decks: Vec::new(), spawn }
}

pub fn fields(plan: &Plan) -> Vec<PathField> {
    plan.streets.iter().map(|s| path_field(&s.path, HM, 14.0)).collect()
}

fn hm_i(x: f32) -> usize {
    (((x + HALF) / WORLD * HM as f32) as i32).clamp(0, HM as i32 - 1) as usize
}
fn hm_p(i: usize, j: usize) -> Vec2 {
    Vec2::new((i as f32 + 0.5) / HM as f32 * WORLD - HALF, (j as f32 + 0.5) / HM as f32 * WORLD - HALF)
}
// the part of the world the town touches
const X0: f32 = -62.0;
const X1: f32 = 142.0;
const Z0: f32 = 86.0;
const Z1: f32 = 199.0;

/// Distance from a point to a building's footprint (negative inside).
fn bld_sd(b: &Bld, p: Vec2) -> f32 {
    let d = p - b.c;
    let (s, co) = b.yaw.sin_cos();
    let (lx, lz) = (d.x * co - d.y * s, d.x * s + d.y * co);
    let q = Vec2::new(lx.abs() - b.half.x, lz.abs() - b.half.z);
    q.max(Vec2::ZERO).length() + q.x.max(q.y).min(0.0)
}

/// Level the ground of the town, make a pad for every building and a bed for the streets.
pub fn grade(plan: &Plan, f: &[PathField], height: &mut [f32], water_abs: &mut [f32]) {
    let (i0, i1, j0, j1) = (hm_i(X0), hm_i(X1), hm_i(Z0), hm_i(Z1));
    // the plane that fits the ground as it lies, kept gentle
    let (mut n, mut sx, mut sz, mut sh) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    let mut pts = Vec::new();
    for j in (j0..j1).step_by(6) {
        for i in (i0..i1).step_by(6) {
            let p = hm_p(i, j);
            if sd(p.x, p.y) < 0.0 {
                pts.push((p, height[j * HM + i]));
                n += 1.0;
                sx += p.x;
                sz += p.y;
                sh += height[j * HM + i];
            }
        }
    }
    let (mx, mz, mh) = (sx / n, sz / n, sh / n);
    let (mut sxx, mut szz, mut sxz, mut sxh, mut szh) = (0.0f32, 0.0f32, 0.0f32, 0.0f32, 0.0f32);
    for (p, h) in &pts {
        let (dx, dz, dh) = (p.x - mx, p.y - mz, h - mh);
        sxx += dx * dx;
        szz += dz * dz;
        sxz += dx * dz;
        sxh += dx * dh;
        szh += dz * dh;
    }
    let det = (sxx * szz - sxz * sxz).max(1e-3);
    let gx = ((sxh * szz - szh * sxz) / det).clamp(-0.007, 0.007);
    let gz = ((szh * sxx - sxh * sxz) / det).clamp(-0.007, 0.007);
    let level = |x: f32, z: f32| mh + (x - mx) * gx + (z - mz) * gz + fbm2(x / 27.0, z / 27.0, 2, 771, 0) * 0.14;
    if std::env::var("DIRT_STATS").is_ok() {
        eprintln!("town: ground at {mh:.2} m, falling {gx:.4} east and {gz:.4} north");
    }
    for j in j0..=j1 {
        for i in i0..=i1 {
            let p = hm_p(i, j);
            let d = sd(p.x, p.y);
            if d < 20.0 {
                let idx = j * HM + i;
                height[idx] = lerp(height[idx], level(p.x, p.y), 1.0 - smoothstep(0.0, 20.0, d));
            }
        }
    }
    for b in &plan.blds {
        let y = bilinear(height, HM, b.c.x, b.c.y);
        let r = b.half.x.max(b.half.z) + 7.0;
        for j in hm_i(b.c.y - r)..=hm_i(b.c.y + r) {
            for i in hm_i(b.c.x - r)..=hm_i(b.c.x + r) {
                let d = bld_sd(b, hm_p(i, j)) - 1.0;
                if d < 4.0 {
                    let idx = j * HM + i;
                    height[idx] = lerp(height[idx], y, 1.0 - smoothstep(0.0, 4.0, d));
                }
            }
        }
    }
    for (si, st) in plan.streets.iter().enumerate().rev() {
        let fld = &f[si];
        let len = st.path.length();
        let n = len.ceil() as usize + 1;
        let raw: Vec<f32> = (0..n).map(|k| {
            let (p, _) = st.path.at(k as f32);
            bilinear(height, HM, p.x, p.y)
        }).collect();
        let mut prof = raw.clone();
        for _ in 0..3 {
            let src = prof.clone();
            for k in 0..n {
                let (mut acc, mut ws) = (0.0, 0.0);
                for o in -7i32..=7 {
                    let w = 1.0 - (o.abs() as f32) / 8.0;
                    acc += src[(k as i32 + o).clamp(0, n as i32 - 1) as usize] * w;
                    ws += w;
                }
                prof[k] = acc / ws;
            }
        }
        // towards a ragged end the street takes the level of what it runs into
        let ends = |s: f32| -> f32 { (if st.ragged[0] { smoothstep(1.0, 10.0, s) } else { 1.0 }) * (if st.ragged[1] && si == 0 { smoothstep(1.0, 10.0, len - s) } else { 1.0 }) };
        for k in 0..n {
            prof[k] = lerp(raw[k], prof[k], ends(k as f32));
        }
        for j in j0..=j1 {
            for i in i0..=i1 {
                let idx = j * HM + i;
                let d = fld.dist[idx];
                if d > st.half + 7.0 {
                    continue;
                }
                let p = hm_p(i, j);
                let s = fld.s[idx];
                // (beyond its last point a path has no sides)
                if s <= 0.01 || s >= len - 0.01 {
                    continue;
                }
                let sc = s.clamp(0.0, (n - 1) as f32 - 0.001);
                let pr = lerp(prof[sc as usize], prof[(sc as usize + 1).min(n - 1)], sc.fract());
                let crown = 0.04 * (1.0 - (d / st.half).min(1.0).powi(2));
                let fall = 0.05 * smoothstep(st.half + 0.3, st.half + 3.0, d);
                let target = pr + crown - fall + fbm2(p.x / 6.0, p.y / 6.0, 2, 773, 0) * 0.012;
                let w = ends(s);
                height[idx] = lerp(height[idx], target, (1.0 - smoothstep(st.half + 1.5, st.half + 7.0, d)) * w);
                // rain water stands under the road: the deeper holes hold it
                if d < st.half - 0.15 && w > 0.7 && s > st.s0 {
                    let table = lerp(0.085, 0.04, smoothstep(-0.1, 0.4, fbm2(s / 31.0, si as f32 * 5.0, 2, 775, 0)));
                    water_abs[idx] = water_abs[idx].max(height[idx] - table);
                }
            }
        }
    }
}

/// Where no forest tree may stand: `big` for those with a trunk to run into.
pub fn no_tree(plan: &Plan, f: &[PathField], x: f32, z: f32, big: bool) -> bool {
    if x < X0 || x > X1 || z < Z0 || z > Z1 {
        return false;
    }
    if sd(x, z) + fbm2(x / 9.0, z / 9.0, 2, 777, 0) * 4.0 < 1.5 {
        return true;
    }
    if plan.blds.iter().any(|b| bld_sd(b, Vec2::new(x, z)) < if big { 3.0 } else { 1.2 }) {
        return true;
    }
    plan.streets.iter().enumerate().any(|(si, st)| bilinear(&f[si].dist, HM, x, z) < st.half + if big { 4.6 } else { 1.6 })
}

/// The trees of the town itself: birches and aspens in the yards, rowan and lilac by the doors.
pub fn plant(plan: &Plan, height: &[f32], trees: &mut Vec<TreeInst>, cyls: &mut Vec<CylCollider>) {
    let mut rng = Rng::new(60611);
    for (c, species, scale) in &plan.trees {
        let h = bilinear(height, HM, c.x, c.y);
        let big = matches!(species, Species::Birch | Species::Aspen);
        let g = rng.range(0.9, 1.1);
        trees.push(TreeInst { pos: Vec3::new(c.x, h - if big { 0.12 } else { 0.05 }, c.y), yaw: rng.range(0.0, 6.283), scale: *scale, species: *species, variant: rng.int(3) as u8, tint: [g, g, g * 0.96] });
        if big {
            cyls.push(CylCollider { x: c.x, z: c.y, r: 0.15 * scale, top: h + 6.0, tree: trees.len() as u32 - 1, prop: u32::MAX, breakable: false });
        }
    }
}

/// What the ground is made of: gravel under the asphalt, sand on the verges, trodden earth and thin grass in the yards.
pub fn paint(plan: &Plan, f: &[PathField], splat: &mut [[u8; 4]], aux: &mut [[u8; 4]], detail: &mut [[u8; 4]]) {
    let track_d = |p: Vec2| -> f32 {
        let mut d = 1e9f32;
        for (pts, hw) in &plan.tracks {
            for w in pts.windows(2) {
                d = d.min(seg_dist(p, w[0], w[1]).0 - hw);
            }
        }
        d
    };
    let at = |x: f32, z: f32| -> ([f32; 4], f32, f32, f32, f32) {
        // -> (dirt, mud, rock, forest), how much of it is ours, grass, road-ness, shade
        let p = Vec2::new(x, z);
        let n1 = fbm2(x / 2.2, z / 2.2, 3, 401, 0);
        let n2 = fbm2(x / 11.0, z / 11.0, 2, 781, 0);
        let block = 1.0 - smoothstep(-2.5, 3.5, sd(x, z) + fbm2(x / 9.0, z / 9.0, 2, 777, 0) * 4.0);
        // the yards: earth trodden bare in patches, thin grass between
        let mut dirt = saturate(0.34 + n2 * 0.9 + n1 * 0.3);
        let mut rock = 0.06 * saturate(0.5 + n1);
        let mut grass = saturate(0.62 - n2 * 0.9) * 0.6;
        let mut road = 0.0f32;
        let mut k = block;
        let mut shade = 1.0f32;
        let td = track_d(p) + n1 * 0.5;
        if td < 1.2 {
            let t = 1.0 - smoothstep(-0.3, 1.2, td);
            dirt = lerp(dirt, 0.72, t);
            rock = lerp(rock, 0.28 * saturate(0.6 + n1 * 1.4), t);
            grass *= 1.0 - t;
            road = road.max(t * 0.8);
        }
        for b in &plan.blds {
            let d = bld_sd(b, p);
            if d < 3.0 {
                // bare, shaded earth against the walls
                let t = 1.0 - smoothstep(0.3, 2.2 + n1 * 0.8, d);
                dirt = lerp(dirt, 0.85, t);
                grass *= 1.0 - (1.0 - smoothstep(0.2, 1.3, d));
                shade = shade.min(lerp(0.5, 1.0, smoothstep(0.0, 2.6, d)));
                if d < 0.4 {
                    road = 1.0;
                }
            }
        }
        let mut on_road = 0.0f32;
        for (si, st) in plan.streets.iter().enumerate() {
            let d = bilinear(&f[si].dist, HM, x, z);
            if d > st.half + 6.0 {
                continue;
            }
            let (s, t) = st.locate(p);
            let len = st.path.length();
            let ends = (if st.ragged[0] { smoothstep(0.5, 7.0, s) } else { 1.0 }) * (if st.ragged[1] && si == 0 { smoothstep(0.5, 7.0, len - s) } else { 1.0 });
            // (one street's verge weeds must not stand on the asphalt of the street it joins)
            on_road = on_road.max((1.0 - smoothstep(st.half + 0.5, st.half + 1.3, d)) * ends);
            let own = (1.0 - smoothstep(st.half + 2.6, st.half + 5.5, d + n1 * 0.8)) * ends;
            k = k.max(own);
            // the verge: sand and gravel washed off the road, weeds further out
            let verge = (1.0 - smoothstep(st.half + 1.0, st.half + 2.6, d + n1 * 0.7)) * ends;
            dirt = lerp(dirt, 0.8, verge);
            rock = lerp(rock, 0.2, verge);
            grass = lerp(grass, 0.0, verge);
            let paved = si == 0 && t > 0.0 && s > st.pave.0 && s < st.pave.1;
            if !paved {
                // tall weeds stand along the edge of the road, where nothing drives
                let weeds = smoothstep(st.half + 1.2, st.half + 2.2, d) * (1.0 - smoothstep(st.half + 3.4, st.half + 5.0, d)) * ends;
                grass = grass.max(weeds * 0.85 * saturate(0.75 + n2));
                road = road.max(weeds * 0.4);
            } else if d < st.half + KERB_W + PAVE_W + 0.3 {
                grass = 0.0;
                road = 1.0;
                dirt = 0.9;
            }
            // under the asphalt: the gravel bed, hard as rock
            let bed = (1.0 - smoothstep(st.half + 0.55, st.half + 1.0, d)) * ends;
            if s > st.s0 - 1.0 {
                dirt = lerp(dirt, 0.0, bed);
                rock = lerp(rock, 1.0, bed);
                road = road.max(bed);
            }
        }
        ([dirt, 0.0, rock, 0.0], k, grass * (1.0 - on_road), road, shade)
    };
    let (a0, a1, b0, b1) = ((((X0 + HALF) / WORLD) * SM as f32) as usize, (((X1 + HALF) / WORLD) * SM as f32) as usize, (((Z0 + HALF) / WORLD) * SM as f32) as usize, (((Z1 + HALF) / WORLD) * SM as f32) as usize);
    let rows = b1 - b0 + 1;
    let mut out: Vec<Option<([u8; 4], u8)>> = vec![None; rows * (a1 - a0 + 1)];
    let wdt = a1 - a0 + 1;
    par_rows_rect(&mut out, wdt, |j, row| {
        for (i, o) in row.iter_mut().enumerate() {
            let x = ((a0 + i) as f32 + 0.5) / SM as f32 * WORLD - HALF;
            let z = ((b0 + j) as f32 + 0.5) / SM as f32 * WORLD - HALF;
            let (s, k, _, _, _) = at(x, z);
            if k > 0.003 {
                let sum = (s[0] + s[2]).max(1.0);
                *o = Some(([(s[0] / sum * 255.0) as u8, 0, (s[2] / sum * 255.0) as u8, 0], (k * 255.0) as u8));
            }
        }
    });
    for j in 0..rows {
        for i in 0..wdt {
            if let Some((s, k)) = out[j * wdt + i] {
                let idx = (b0 + j) * SM + a0 + i;
                let k = k as f32 / 255.0;
                for c in 0..4 {
                    splat[idx][c] = lerp(splat[idx][c] as f32, s[c] as f32, k) as u8;
                }
                // no ruts, no leaf litter, no moss: neutral ground
                let d = &mut detail[idx];
                *d = [lerp(d[0] as f32, 0.0, k) as u8, lerp(d[1] as f32, 127.0, k) as u8, lerp(d[2] as f32, 0.0, k * 0.8) as u8, lerp(d[3] as f32, 0.0, k) as u8];
            }
        }
    }
    for j in hm_i(Z0)..=hm_i(Z1) {
        for i in hm_i(X0)..=hm_i(X1) {
            let p = hm_p(i, j);
            let (_, k, grass, road, shade) = at(p.x, p.y);
            if k > 0.003 {
                let a = &mut aux[j * HM + i];
                a[1] = (lerp(a[1] as f32, 255.0, k * 0.85) * lerp(1.0, shade, k)) as u8;
                a[2] = lerp(a[2] as f32, grass * 255.0, k) as u8;
                a[3] = lerp(a[3] as f32, road * 255.0, k) as u8;
            }
        }
    }
}

fn par_rows_rect<T: Send>(data: &mut [T], w: usize, f: impl Fn(usize, &mut [T]) + Sync) {
    let threads = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(4).min(16);
    let rows = data.len() / w;
    let per = (rows + threads - 1) / threads;
    std::thread::scope(|s| {
        for (ci, chunk) in data.chunks_mut(per * w).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (r, row) in chunk.chunks_mut(w).enumerate() {
                    f(ci * per + r, row);
                }
            });
        }
    });
}

/// The world's lists, as the town adds to them.
pub struct Out<'a> {
    pub height: &'a [f32],
    pub props: &'a mut Vec<PropInst>,
    pub boxes: &'a mut Vec<BoxCollider>,
    pub cyls: &'a mut Vec<CylCollider>,
    pub overlays: &'a mut Vec<Overlay>,
    pub lamps: &'a mut Vec<(Vec3, u32)>,
    pub loose: &'a mut Vec<LooseInst>,
    decks: Vec<DeckSeg>,
}

impl Out<'_> {
    /// The ground, or the pavement where there is one.
    fn h(&self, x: f32, z: f32) -> f32 {
        let g = bilinear(self.height, HM, x, z);
        let p = Vec2::new(x, z);
        for d in &self.decks {
            let q = p - d.c;
            let (s, co) = d.yaw.sin_cos();
            let (lx, lz) = (q.x * co - q.y * s, q.x * s + q.y * co);
            if lx.abs() <= d.half.x && lz.abs() <= d.half.y {
                return g.max(d.top + d.slope * lx);
            }
        }
        g
    }
    /// Set down one of the scanned things (the rules are those of the village's junk).
    fn junk(&mut self, name: &str, x: f32, z: f32, yaw: f32, pose: f32, lift: f32, size: f32) -> usize {
        let id = junk_id(name);
        let mut h = crate::scan::half(name) * size;
        if pose > 0.5 {
            h = Vec3::new(h.x, h.z, h.y);
        }
        let y = self.h(x, z) + lift + h.y;
        self.props.push(PropInst { kind: PropKind::Junk, pos: Vec3::new(x, y, z), yaw, scale: Vec3::new(size, pose, 0.0), variant: id });
        let pi = self.props.len() - 1;
        if matches!(name, "lamp_arm" | "manhole" | "powerbox") {
        } else if name.starts_with("pole") || name == "lamp_post" {
            self.cyls.push(CylCollider { x, z, r: 0.13, top: y + h.y, tree: u32::MAX, prop: pi as u32, breakable: false });
        } else if JUNK[id as usize].1 {
            self.boxes.push(BoxCollider { center: Vec3::new(x, y, z), half: h, yaw, fragile: false, prop: pi });
        } else {
            self.cyls.push(CylCollider { x, z, r: (h.x.max(h.z) * 0.72).max(0.16), top: y + h.y, tree: u32::MAX, prop: pi as u32, breakable: true });
        }
        pi
    }
    /// One of the town's own models, standing on the ground, with a box to run into.
    fn solid(&mut self, model: u8, c: Vec2, yaw: f32, half: Vec3) -> usize {
        let y = self.h(c.x, c.y);
        self.props.push(PropInst { kind: PropKind::Town, pos: Vec3::new(c.x, y, c.y), yaw, scale: Vec3::ONE, variant: model });
        let pi = self.props.len() - 1;
        if half.x > 0.0 {
            self.boxes.push(BoxCollider { center: Vec3::new(c.x, y + half.y, c.y), half, yaw, fragile: false, prop: pi });
        }
        pi
    }
    /// ... with posts to run into instead (own coordinates).
    fn posts(&mut self, model: u8, c: Vec2, yaw: f32, posts: &[(f32, f32)], r: f32, top: f32) -> usize {
        let pi = self.solid(model, c, yaw, Vec3::ZERO);
        let y = self.props[pi].pos.y;
        let (s, co) = yaw.sin_cos();
        for (lx, lz) in posts {
            self.cyls.push(CylCollider { x: c.x + lx * co + lz * s, z: c.y - lx * s + lz * co, r, top: y + top, tree: u32::MAX, prop: u32::MAX, breakable: false });
        }
        pi
    }
    /// A wooden pole of the line, with a lamp on its arm over the road (`to_road` is the unit direction to it).
    fn pole(&mut self, c: Vec2, to_road: Vec2, lamp: bool, ubox: bool) {
        let y = bilinear(self.height, HM, c.x, c.y);
        let yaw = (-to_road.x).atan2(-to_road.y);
        // (-sin yaw, -cos yaw) points at the road
        self.props.push(PropInst { kind: PropKind::Pole, pos: Vec3::new(c.x, y, c.y), yaw, scale: Vec3::ONE, variant: 0 });
        self.cyls.push(CylCollider { x: c.x, z: c.y, r: 0.14, top: y + 7.0, tree: u32::MAX, prop: self.props.len() as u32 - 1, breakable: false });
        let cyl = self.cyls.len() as u32 - 1;
        if lamp {
            let (x, z) = (c.x + to_road.x * 0.42, c.y + to_road.y * 0.42);
            let id = junk_id("lamp_arm");
            let h = crate::scan::half("lamp_arm") * 1.25;
            let pos = Vec3::new(x, y + 5.0 + h.y, z);
            self.props.push(PropInst { kind: PropKind::Junk, pos, yaw: yaw + PI, scale: Vec3::new(1.25, 0.0, 0.0), variant: id });
            self.lamps.push((pos + Vec3::new(to_road.x * 0.3, 0.2, to_road.y * 0.3), cyl));
        }
        if ubox {
            let q = c - to_road * 0.75;
            self.junk(if lamp { "ubox_1" } else { "ubox_2" }, q.x, q.y, yaw, 0.0, 0.0, 1.0);
        }
    }
    /// An iron lamp post, leaning a little.
    fn lamp_post(&mut self, c: Vec2, yaw: f32, lean: f32) {
        let pi = self.junk("lamp_post", c.x, c.y, yaw, 0.0, -0.05, 1.3);
        self.props[pi].scale.z = lean;
        self.lamps.push((self.props[pi].pos + Vec3::Y * 1.68, self.cyls.len() as u32 - 1));
    }
}

/// Stand the town up: buildings, kerbs and pavements, poles and lamps, fences, and everything left lying about.
#[allow(clippy::too_many_arguments)]
pub fn populate(plan: &mut Plan, height: &[f32], props: &mut Vec<PropInst>, boxes: &mut Vec<BoxCollider>, cyls: &mut Vec<CylCollider>, overlays: &mut Vec<Overlay>, lamps: &mut Vec<(Vec3, u32)>, loose: &mut Vec<LooseInst>) {
    let mut rng = Rng::new(770077);
    // ---- first clear away what the forest and the roads left here
    {
        let gone = |p: Vec3| -> bool {
            let q = Vec2::new(p.x, p.z);
            if q.x < X0 || q.x > X1 || q.y < Z0 || q.y > Z1 {
                return false;
            }
            sd(q.x, q.y) < 3.0 || plan.streets.iter().any(|st| {
                let (s, t) = st.locate(q);
                t.abs() < st.half + 2.4 && s > 3.0 && s < st.path.length() - 3.0
            })
        };
        let mut buried = vec![false; props.len()];
        for (i, p) in props.iter_mut().enumerate() {
            if matches!(p.kind, PropKind::Rock | PropKind::Log | PropKind::Stump | PropKind::Twig | PropKind::Stones | PropKind::Junk) && gone(p.pos) {
                p.pos.y -= 300.0;
                buried[i] = true;
            }
        }
        for c in cyls.iter_mut() {
            if c.tree == u32::MAX && ((c.prop != u32::MAX && buried[c.prop as usize]) || gone(Vec3::new(c.x, 0.0, c.z))) {
                c.r = 0.0;
            }
        }
        for b in boxes.iter_mut() {
            if buried[b.prop] {
                b.half = Vec3::ZERO;
            }
        }
        for o in overlays.iter_mut() {
            match o {
                Overlay::Rock { c, r } if gone(*c) => {
                    c.y -= 300.0;
                    *r = Vec3::splat(0.01);
                }
                Overlay::Log { a, b, y, .. } if gone(Vec3::new((a.x + b.x) * 0.5, 0.0, (a.y + b.y) * 0.5)) => *y -= 300.0,
                _ => {}
            }
        }
    }
    let mut o = Out { height, props, boxes, cyls, overlays, lamps, loose, decks: Vec::new() };

    // ---- kerbs and the pavement: decks that wheels climb onto
    {
        let st = &plan.streets[0];
        let mut run = |s0: f32, s1: f32, side: f32, kind: u8, decks: &mut Vec<DeckSeg>| {
            let n = ((s1 - s0) / 5.0).ceil().max(1.0) as usize;
            let w = if kind == 0 { KERB_W + PAVE_W } else { KERB_W };
            for k in 0..n {
                let (a, b) = (s0 + (s1 - s0) * k as f32 / n as f32, s0 + (s1 - s0) * (k + 1) as f32 / n as f32);
                let (pa, _) = st.beside(a, side * st.half);
                let (pb, _) = st.beside(b, side * st.half);
                let (pm, tan) = st.beside((a + b) * 0.5, side * (st.half + w * 0.5));
                let (ha, hb) = (bilinear(height, HM, pa.x, pa.y), bilinear(height, HM, pb.x, pb.y));
                let len = (pb - pa).length();
                decks.push(DeckSeg { c: pm, half: Vec2::new(len * 0.5 + 0.01, w * 0.5), yaw: (-tan.y).atan2(tan.x), top: (ha + hb) * 0.5 + KERB_H, slope: (hb - ha) / len.max(0.1), kind });
            }
        };
        run(st.pave.0, st.pave.1, 1.0, 0, &mut o.decks);
        for (a, b) in &st.kerb_r {
            run(*a, *b, -1.0, 1, &mut o.decks);
        }
        for d in &o.decks {
            o.overlays.push(Overlay::Ramp { c: d.c, half: d.half, yaw: d.yaw, top: d.top, slope: d.slope });
        }
    }

    // ---- buildings
    for b in &plan.blds {
        let pi = o.solid(b.model, b.c, b.yaw, b.half);
        let y = o.props[pi].pos.y;
        let (s, co) = b.yaw.sin_cos();
        for (c, h) in &b.extra {
            o.boxes.push(BoxCollider { center: Vec3::new(b.c.x + c.x * co + c.z * s, y + c.y, b.c.y - c.x * s + c.z * co), half: *h, yaw: b.yaw, fragile: false, prop: pi });
        }
    }
    // the chimney of the boiler house
    o.posts(T_CHIMNEY, v(89.6, 132.0), PI, &[(0.0, 0.0)], 1.45, 24.0);
    // bus shelter
    {
        let c = v(77.5, 164.7);
        let y = o.h(c.x, c.y);
        o.props.push(PropInst { kind: PropKind::BusStop, pos: Vec3::new(c.x, y, c.y), yaw: PI, scale: Vec3::ONE, variant: 0 });
        o.boxes.push(BoxCollider { center: Vec3::new(c.x, y + 1.3, c.y), half: Vec3::new(2.1, 1.3, 1.0), yaw: PI, fragile: false, prop: o.props.len() - 1 });
    }

    // ---- the line of poles along the street, a lamp on most of them
    {
        let st = &plan.streets[0];
        let len = st.path.length();
        // (set out from the far end back to the main road, so that the line is not strung on to the village's)
        let mut s = len - 8.0;
        let mut k = 0;
        while s > 7.0 {
            let paved = s > st.pave.0 + 1.0 && s < st.pave.1 - 1.0;
            let (c, tan) = st.beside(s, st.half + if paved { 0.62 } else { 1.9 });
            let in_town = s > st.pave.0 - 24.0 && s < st.pave.1 + 24.0;
            o.pole(c, Vec2::new(tan.y, -tan.x), in_town || k % 2 == 0, k % 3 == 1);
            k += 1;
            s -= if in_town { 19.5 } else { 23.0 };
        }
    }
    // iron lamp posts where the line does not reach
    for (x, z, yaw) in [(14.5f32, 131.0f32, 0.3f32), (39.0, 131.2, 2.0), (59.0, 143.0, 1.2), (64.9, 129.5, 4.0), (-14.2, 135.0, 0.8), (72.0, 153.6, 5.0), (8.2, 164.3, 2.6), (83.2, 164.2, 0.5), (93.0, 137.0, 3.3)] {
        o.lamp_post(v(x, z), yaw, 0.012 + rng.f() * 0.04);
    }

    // ---- the boiler yard: a concrete fence along the south and the east, with a gap where a panel has fallen
    for k in 0..11 {
        let x = 68.75 + k as f32 * 2.5;
        o.fence(v(x, 117.2), 0.0, &mut rng);
    }
    for k in 0..9 {
        let z = 118.45 + k as f32 * 2.5;
        if k != 5 && k != 6 {
            o.fence(v(95.0, z), FRAC_PI_2, &mut rng);
        }
    }
    o.solid(T_RUBBLE + 1, v(95.6, 131.6), 0.4, Vec3::ZERO);
    o.overlays.push(Overlay::Rock { c: Vec3::new(95.6, o.h(95.6, 131.6) - 0.1, 131.6), r: Vec3::new(1.5, 0.5, 1.1) });
    // behind the garages too, a few panels
    for k in 0..4 {
        o.fence(v(-6.1, 128.0 + k as f32 * 2.5), FRAC_PI_2, &mut rng);
    }

    // ---- signs, on posts that were straight once
    {
        let st = &plan.streets[0];
        let len = st.path.length();
        let mut sign = |o: &mut Out, model: u8, s: f32, side: f32, rev: bool| {
            let (c, tan) = st.beside(s, side * (st.half + if side > 0.0 && s > st.pave.0 && s < st.pave.1 { 0.5 } else { 1.25 }));
            let face = if rev { tan } else { -tan };
            o.posts(model, c, face.x.atan2(face.y), &[(0.0, 0.0)], 0.05, 2.6);
        };
        sign(&mut o, T_SIGN, 15.0, -1.0, false);
        sign(&mut o, T_SIGN + 1, 31.0, -1.0, false);
        sign(&mut o, T_SIGN, len - 15.0, 1.0, true);
        sign(&mut o, T_SIGN + 1, len - 30.0, 1.0, true);
        sign(&mut o, T_SIGN + 2, s_near(&st.path, v(69.5, 158.0)), -1.0, false);
        sign(&mut o, T_SIGN + 2, s_near(&st.path, v(90.5, 158.0)), 1.0, true);
        o.posts(T_SIGN + 3, v(65.1, 153.0), PI, &[(0.0, 0.0)], 0.05, 2.6);
    }
    o.posts(T_BOARD, v(13.2, 164.2), PI + 0.06, &[(-0.85, 0.0), (0.85, 0.0)], 0.07, 2.2);

    // ---- the yard behind the big block
    o.posts(T_SWING, v(20.0, 127.6), 0.2, &[(-1.6, -0.7), (-1.6, 0.7), (1.6, -0.7), (1.6, 0.7)], 0.06, 2.3);
    {
        let pi = o.solid(T_SANDBOX, v(27.5, 128.2), 0.1, Vec3::ZERO);
        let y = o.props[pi].pos.y;
        o.cyls.push(CylCollider { x: 27.5, z: 128.2, r: 0.12, top: y + 2.2, tree: u32::MAX, prop: u32::MAX, breakable: false });
        o.overlays.push(Overlay::Deck { c: v(27.5, 128.2), half: Vec2::new(1.25, 1.25), yaw: 0.1, top: y + 0.22 });
    }
    o.posts(T_CARPET, v(34.5, 127.4), -0.15, &[(-1.3, 0.0), (1.3, 0.0)], 0.05, 2.0);
    o.posts(T_CLOTHES, v(42.5, 127.8), 0.08, &[(-3.0, 0.0), (3.0, 0.0)], 0.06, 2.1);
    o.posts(T_CLOTHES, v(42.3, 125.4), 0.03, &[(-3.0, 0.0), (3.0, 0.0)], 0.06, 2.1);
    o.solid(T_BINS, v(8.0, 128.4), 0.05, Vec3::new(2.3, 0.85, 1.25));
    // by every entrance: a bench either side, an urn, a boot scraper's worth of rubbish
    for (k, ex) in [12.0f32, 28.0, 44.0].iter().enumerate() {
        let z = 144.2 - KHR_HALF.z;
        o.junk("bench", ex - 2.75, z - 1.3, FRAC_PI_2, 0.0, 0.0, 1.25);
        if k != 1 {
            o.junk("bench", ex + 2.75, z - 1.35, -FRAC_PI_2 + 0.05, 0.0, 0.0, 1.25);
        }
        o.posts(T_URN, v(ex + 1.75, z - 2.5), 0.0, &[(0.0, 0.0)], 0.22, 0.6);
        if k == 2 {
            o.junk("trashbag", ex + 2.3, z - 2.4, 1.0, 0.0, 0.0, 1.0);
            o.junk("bucket", ex - 1.5, z - 0.5, 0.4, 0.0, 0.0, 1.0);
        }
    }
    o.junk("bench", 24.8, 129.6, 1.7, 0.0, 0.0, 1.25);
    o.junk("picnic", 36.5, 124.6, 0.4, 0.0, 0.0, 0.8);
    o.junk("car_tarp", 46.5, 130.4, 0.06, 0.0, 0.0, 1.0);
    for (x, z, yaw, var) in [(17.5f32, 130.5f32, 0.05f32, 0u8), (30.5, 130.6, PI - 0.08, 1), (8.5, 160.25, 0.02, 2), (49.5, 160.2, PI + 0.03, 0), (-13.6, 130.2, FRAC_PI_2 + 0.1, 1), (73.0, 137.6, 1.2, 2)] {
        let y = o.h(x, z);
        o.loose.push(LooseInst { kind: LooseKind::Car, pos: Vec3::new(x, y, z), yaw, variant: var });
    }
    // rubbish round the bins
    for (name, dx, dz, pose) in [("trashbag", 2.9f32, 0.6f32, 0.0f32), ("trashbag", 3.3, -0.2, 0.0), ("trashbag", -2.8, 0.9, 0.0), ("crate_1", 2.8, -1.0, 0.0), ("tyre", -3.0, -0.4, 1.0), ("bucket", 0.4, 1.7, 0.0), ("trashcan", -1.2, 1.75, 0.0)] {
        o.junk(name, 8.0 + dx, 128.4 + dz, rng.range(0.0, 6.28), pose, 0.0, 1.0);
    }

    // ---- the garages: what stands and lies in front of doors that have not been opened for years
    for (name, x, z, pose, lift) in [
        ("tyre", -13.4f32, 124.6f32, 1.0f32, 0.0f32), ("tyre", -13.4, 124.62, 1.0, 0.168), ("tyre", -13.35, 124.6, 1.0, 0.336), ("tyre", -14.3, 124.3, 1.0, 0.0), ("rim", -13.0, 123.7, 1.0, 0.0),
        ("barrel_a", -12.9, 133.7, 0.0, 0.0), ("barrel_b", -13.1, 134.45, 0.0, 0.0), ("barrel_c", -13.6, 141.2, 1.0, 0.0), ("jerrycan", -13.0, 137.3, 0.0, 0.0), ("crate_2", -12.95, 140.2, 0.0, 0.0),
        ("propane", -13.05, 145.3, 0.0, 0.0), ("stove", -12.8, 147.3, 0.0, 0.0), ("handtruck", -13.2, 127.7, 0.0, 0.0), ("ladder", -5.6, 146.6, 0.0, 0.0), ("cement", -12.9, 143.9, 0.0, 0.0), ("cement", -12.9, 143.95, 0.0, 0.19),
    ] {
        o.junk(name, x, z, rng.range(0.0, 6.28), pose, lift, 1.0);
    }
    o.solid(T_RUBBLE, v(-9.3, 149.4), 1.1, Vec3::ZERO);
    o.overlays.push(Overlay::Rock { c: Vec3::new(-9.3, o.h(-9.3, 149.4) - 0.15, 149.4), r: Vec3::new(1.6, 0.6, 1.3) });

    // ---- the shop: crates by the back door, a bench and a bin in front; the kiosk and the bus stop
    // (yaw: negative = any way round)
    for (name, x, z, yaw, lift, size) in [
        ("crate_1", 9.2f32, 174.3f32, -1.0f32, 0.0f32, 1.0f32),
        ("crate_1", 9.25, 174.35, -1.0, 0.46, 1.0),
        ("crate_2", 8.1, 174.5, -1.0, 0.0, 1.0),
        ("crate_mil", 6.6, 174.4, -1.0, 0.0, 1.0),
        ("barrel_c", 10.6, 173.0, -1.0, 0.0, 1.0),
        ("trashcan", -0.9, 163.9, -1.0, 0.0, 1.0),
        ("bench", 6.4, 164.25, PI, 0.0, 1.25),
        ("trashcan", 85.4, 164.0, -1.0, 0.0, 1.0),
        ("trashbag", 90.3, 165.3, -1.0, 0.0, 1.0),
        ("crate_2", 90.2, 166.5, -1.0, 0.0, 1.0),
        ("trashcan", 80.6, 164.2, -1.0, 0.0, 1.0),
        ("bench", 30.5, 164.3, PI, 0.0, 1.25),
        ("bench", 52.0, 164.3, PI, 0.0, 1.25),
        ("bucket", 62.0, 164.6, -1.0, 0.0, 1.0),
        ("wcan", 38.0, 164.7, -1.0, 0.0, 1.9),
        ("bench", 83.5, 151.9, 0.0, 0.0, 1.25),
        ("barrel_a", 91.3, 152.5, -1.0, 0.0, 1.05),
        ("bucket", 91.9, 152.9, -1.0, 0.0, 1.0),
    ] {
        o.junk(name, x, z, if yaw < 0.0 { rng.range(0.0, 6.28) } else { yaw }, 0.0, lift, size);
    }
    o.junk("powerbox", 3.5 + SHOP_HALF.x + 0.12, 171.0, FRAC_PI_2, 0.0, 1.2, 1.0);
    o.junk("ubox_2", 69.6, 150.2, FRAC_PI_2, 0.0, 0.0, 1.0);
    // manholes in the roadway and in the yard
    for (x, z) in [(22.0f32, 157.0f32), (70.5, 159.1), (30.0, 133.4), (62.4, 141.0)] {
        o.junk("manhole", x, z, rng.range(0.0, 6.28), 0.0, 0.012, 1.0);
    }
    // ---- the boiler yard: drums, a heap of slag, the compressor nobody came back for
    for (name, x, z, pose) in [
        ("barrel_a", 74.2f32, 124.0f32, 0.0f32), ("barrel_b", 74.9, 123.6, 0.0), ("barrel_a", 73.6, 123.2, 0.0), ("barrel_c", 72.4, 121.4, 1.0), ("compressor", 88.5, 121.2, 0.0), ("generator", 85.6, 120.3, 0.0),
        ("crate_mil", 84.0, 139.4, 0.0), ("tyre", 90.8, 138.6, 1.0), ("tyre", 91.4, 137.9, 1.0), ("propane", 74.3, 136.4, 0.0), ("propane", 74.0, 136.8, 0.0), ("cement", 86.5, 137.6, 0.0), ("rim", 92.2, 124.8, 1.0),
    ] {
        o.junk(name, x, z, rng.range(0.0, 6.28), pose, 0.0, 1.0);
    }
    o.solid(T_RUBBLE + 2, v(70.6, 120.6), 0.0, Vec3::ZERO);
    o.overlays.push(Overlay::Rock { c: Vec3::new(70.6, o.h(70.6, 120.6) - 0.2, 120.6), r: Vec3::new(2.3, 1.0, 1.9) });
    o.cyls.push(CylCollider { x: 70.6, z: 120.6, r: 1.0, top: o.h(70.6, 120.6) + 0.9, tree: u32::MAX, prop: u32::MAX, breakable: false });
    // ---- the lane ends at two blocks; more of them where the asphalt gives out
    for (name, x, z, yaw) in [("barrier_1", 60.6f32, 123.2f32, 0.1f32), ("barrier_2", 63.3, 123.0, -0.2), ("barrier_2", -23.4, 150.4, 1.2), ("barrier_1", 99.4, 148.6, 1.5), ("barrier_1", 2.6, 153.9, 0.25)] {
        o.junk(name, x, z, yaw, 0.0, -0.04, 1.0);
    }
    // heaps of broken slab and brick where they were tipped
    for (m, x, z, yaw, r) in [(0u8, 54.6f32, 153.2f32, 0.6f32, 1.3f32), (1, -5.6, 152.6, 2.2, 1.2), (0, 96.6, 162.6, 4.0, 1.3), (1, 44.0, 121.6, 1.0, 1.2), (0, 66.4, 121.9, 3.0, 1.3)] {
        o.solid(T_RUBBLE + m, v(x, z), yaw, Vec3::ZERO);
        let y = o.h(x, z);
        o.overlays.push(Overlay::Rock { c: Vec3::new(x, y - 0.15, z), r: Vec3::new(r, 0.55, r * 0.85) });
    }
    // ---- the heating main: its supports and the pipes themselves stop a truck
    {
        let mut along = 0.0;
        for w in plan.pipe.windows(2) {
            let (a, b) = (w[0], w[1]);
            let len = (b - a).length();
            let dir = (b - a) / len;
            let yaw = (-dir.y).atan2(dir.x);
            // (over the lane the pipes are overhead: only the legs of the arch stand in the way)
            let mut parts = vec![(0.0f32, len)];
            let (a0, a1) = (plan.arch.0 - along + 0.45, plan.arch.1 - along - 0.45);
            if a0 < len && a1 > 0.0 {
                parts = vec![(0.0, a0.max(0.0)), (a1.min(len), len)];
            }
            for (p0, p1) in parts {
                if p1 - p0 < 0.2 {
                    continue;
                }
                let n = ((p1 - p0) / 4.0).ceil() as usize;
                for k in 0..n {
                    let (s0, s1) = (p0 + (p1 - p0) * k as f32 / n as f32, p0 + (p1 - p0) * (k + 1) as f32 / n as f32);
                    let c = a + dir * (s0 + s1) * 0.5;
                    let y = o.h(c.x, c.y);
                    o.boxes.push(BoxCollider { center: Vec3::new(c.x, y + 0.65, c.y), half: Vec3::new((s1 - s0) * 0.5, 0.65, 0.55), yaw, fragile: false, prop: 0 });
                }
            }
            along += len;
        }
    }
    plan.decks = std::mem::take(&mut o.decks);
}

impl Out<'_> {
    fn fence(&mut self, c: Vec2, yaw: f32, rng: &mut Rng) {
        let y = bilinear(self.height, HM, c.x, c.y);
        self.props.push(PropInst { kind: PropKind::FencePanel, pos: Vec3::new(c.x, y - 0.05, c.y), yaw: yaw + rng.sf() * 0.02, scale: Vec3::ONE, variant: rng.int(3) as u8 });
        self.boxes.push(BoxCollider { center: Vec3::new(c.x, y + 1.25, c.y), half: Vec3::new(1.25, 1.3, 0.12), yaw, fragile: false, prop: self.props.len() - 1 });
    }
}

/// Cut the holes of the streets into the fine deformation layer (`def` texels across the world, `unit` metres per step).
pub fn stamp(plan: &Plan, deform: &mut [i16], def: usize, unit: f32) {
    let texel = WORLD / def as f32;
    for h in &plan.holes {
        let reach = h.r.x.max(h.r.y) * 1.7 + 0.4;
        let (i0, i1) = ((((h.c.x - reach + HALF) / texel) as i32).max(1) as usize, (((h.c.x + reach + HALF) / texel) as i32).min(def as i32 - 2) as usize);
        let (j0, j1) = ((((h.c.y - reach + HALF) / texel) as i32).max(1) as usize, (((h.c.y + reach + HALF) / texel) as i32).min(def as i32 - 2) as usize);
        let side = Vec2::new(-h.dir.y, h.dir.x);
        for j in j0..=j1 {
            for i in i0..=i1 {
                let p = Vec2::new((i as f32 + 0.5) * texel - HALF, (j as f32 + 0.5) * texel - HALF);
                let d = p - h.c;
                // the edge of a hole is ragged, and no hole is an ellipse
                let rag = gnoise2(p.x * 2.6, p.y * 2.6, 931, 0) * 0.24 + gnoise2(p.x * 7.5, p.y * 7.5, 932, 0) * 0.09;
                let q = Vec2::new(d.dot(h.dir) / h.r.x, d.dot(side) / h.r.y).length() + rag;
                let v = if q < 1.0 {
                    // steep broken walls, an uneven floor
                    let floor = 0.72 + 0.28 * (0.5 + 0.5 * gnoise2(p.x * 4.0, p.y * 4.0, 933, 0));
                    -h.depth * floor * (1.0 - smoothstep(0.72, 1.0, q)) - 0.014
                } else {
                    // round it the surface is cracked and crumbling: a few millimetres down, which the shader reads
                    let ring = 1.0 + (0.3 / h.r.x.min(h.r.y)).min(0.9);
                    -0.006 * (1.0 - smoothstep(1.0, ring, q))
                };
                if v < -0.0004 {
                    let idx = j * def + i;
                    deform[idx] = deform[idx].min((v / unit).round() as i16);
                }
            }
        }
    }
}

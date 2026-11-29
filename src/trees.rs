//! Procedural taiga vegetation: spruce, pine, birch, saplings, bushes, dead trees. Three LODs each.
use crate::mesh::*;
use crate::render::ModelDesc;
use crate::texgen::*;
use crate::util::*;
use glam::{Vec2, Vec3};

fn trunk(b: &mut MeshBuilder, path: &[Vec3], r0: f32, r_top: f32, segs: usize, flare: f32) {
    let y0 = path[0].y;
    let y1 = path[path.len() - 1].y;
    // a tree does not stand on a cone: the butt swells smoothly into the roots over the last half metre,
    // which takes several closely spaced rings near the ground
    let mut pts: Vec<Vec3> = Vec::new();
    let detailed = flare > 0.05 && segs >= 7 && y0 < 0.0 && y1 > 4.0;
    if detailed {
        let at = |y: f32| -> Vec3 {
            for w in path.windows(2) {
                if y <= w[1].y {
                    let f = ((y - w[0].y) / (w[1].y - w[0].y).max(1e-4)).clamp(0.0, 1.0);
                    return w[0].lerp(w[1], f);
                }
            }
            path[path.len() - 1]
        };
        for y in [y0, -0.06, 0.08, 0.2, 0.36, 0.6, 0.95, 1.45] {
            pts.push(at(y));
        }
        pts.extend(path.iter().filter(|p| p.y > 2.0));
    } else {
        pts.extend_from_slice(path);
    }
    let n = pts.len();
    let rad: Vec<f32> = pts.iter().map(|p| {
        let f = saturate((p.y - y0) / (y1 - y0).max(1e-3));
        let base = lerp(r0, r_top, f.powf(0.85));
        if detailed {
            base * (1.0 + flare * 1.25 * (-(p.y.max(-0.05) + 0.05) / 0.26).exp())
        } else {
            base * (1.0 + flare * (1.0 - (f * path.len() as f32 / 1.5).min(1.0)).powi(2))
        }
    }).collect();
    let first = b.mesh.verts.len();
    b.tube(&pts, &|i| rad[i.min(n - 1)], segs, true);
    if detailed {
        // root buttresses: the foot of the trunk is lobed, not round; and bark near the ground is dark and damp
        let w = segs + 1;
        let lobes = 3.0 + (r0 * 37.0).fract() * 2.99;
        let phase = r0 * 91.0;
        for (i, c) in pts.iter().enumerate() {
            let k = (-(c.y.max(-0.05) + 0.05) / 0.22).exp();
            let shade = lerp(0.5, 1.0, smoothstep(-0.05, 1.3, c.y));
            for q in 0..w {
                let v = &mut b.mesh.verts[first + i * w + q];
                let (dx, dz) = (v.pos[0] - c.x, v.pos[2] - c.z);
                let ang = dz.atan2(dx);
                let lobe = ((ang * lobes.floor() + phase).sin() * 0.5 + 0.5).powf(1.6);
                let g = 1.0 + flare * 0.95 * k * lobe;
                v.pos[0] = c.x + dx * g;
                v.pos[2] = c.z + dz * g;
                for ch in 0..3 {
                    v.color[ch] = (v.color[ch] as f32 * shade) as u8;
                }
            }
        }
    }
}

// ------------------------------------------------------------------------------------------------
// A tree is planned once (skeleton and where every sprig of leaves hangs) and then built at three
// levels of detail from the same plan, so that the levels agree in shape.
// ------------------------------------------------------------------------------------------------

/// One spray of leaves or needles: a small card growing out of a twig.
struct Sprig {
    at: Vec3,
    dir: Vec3,
    side: Vec3,
    len: f32,
    width: f32,
    tile: u8,
    shade: f32,
    /// how far out on its branch it sits (0..1): the tips sway most
    sway: f32,
    sag: f32,
    /// keeps its place in the coarser models (sprigs that outline the crown)
    key: bool,
}

struct Limb {
    pts: Vec<Vec3>,
    r0: f32,
    r1: f32,
    /// 0 trunk, 1 bough, 2 twig
    order: u8,
    col: [u8; 4],
}

struct Plan {
    limbs: Vec<Limb>,
    sprigs: Vec<Sprig>,
    flare: f32,
}

fn perp(d: Vec3) -> Vec3 {
    let a = if d.y.abs() < 0.9 { Vec3::Y } else { Vec3::X };
    d.cross(a).normalize()
}

fn rot_about(v: Vec3, axis: Vec3, ang: f32) -> Vec3 {
    glam::Quat::from_axis_angle(axis, ang) * v
}

/// Point and tangent on a polyline at parameter s in 0..1.
fn along(pts: &[Vec3], s: f32) -> (Vec3, Vec3) {
    let n = pts.len() - 1;
    let x = s.clamp(0.0, 1.0) * n as f32;
    let i = (x as usize).min(n - 1);
    let f = x - i as f32;
    (pts[i].lerp(pts[i + 1], f), (pts[i + 1] - pts[i]).normalize_or(Vec3::Y))
}

struct Style {
    bark: u8,
    bark_scale: f32,
    leaf: u8,
    /// roughness override of the leaves
    rough: f32,
    /// vertex colour of the trunk at a height (0..1 of the tree)
    trunk_col: fn(f32, f32) -> [f32; 3],
    /// how much a sprig is folded along its spine
    fold: f32,
    /// texture of the far model's big cards: a whole spray filling the tile
    far: u8,
}

fn build(plan: &Plan, st: &Style, lod: usize) -> ModelDesc {
    let mut tb = MeshBuilder::new();
    // (trees are counted in thousands: their sides are set by hand, level by level)
    tb.detail = 1;
    tb.uv_scale = st.bark_scale;
    let height = plan.limbs[0].pts.last().unwrap().y.max(0.5);
    for l in &plan.limbs {
        tb.mat(st.bark, M_DEFAULT, l.col, 0.0);
        let n = l.pts.len();
        match l.order {
            0 => {
                // the trunk: fewer rings and sides further away
                let keep = [1, 2, 4][lod];
                let mut pts: Vec<Vec3> = l.pts.iter().step_by(keep).copied().collect();
                if (n - 1) % keep != 0 {
                    pts.push(l.pts[n - 1]);
                }
                let first = tb.mesh.verts.len();
                trunk(&mut tb, &pts, l.r0, l.r1, [24, 9, 5][lod], plan.flare);
                for v in &mut tb.mesh.verts[first..] {
                    let k = v.color[0] as f32 / 255.0;
                    let c = (st.trunk_col)(v.pos[1] / height, v.pos[1]);
                    v.color = [(c[0] * k * 255.0).min(255.0) as u8, (c[1] * k * 255.0).min(255.0) as u8, (c[2] * k * 255.0).min(255.0) as u8, 255];
                }
            }
            1 => {
                // boughs: a few sides and segments close by, sticks further off, the thin ones not at all
                if l.r0 < [0.0, 0.03, 0.06][lod] {
                    continue;
                }
                let segs = [3usize, 2, 1][lod].min(n - 1);
                let pts: Vec<Vec3> = (0..=segs).map(|i| l.pts[i * (n - 1) / segs]).collect();
                let m = segs as f32;
                tb.tube(&pts, &|i| lerp(l.r0, l.r1, (i as f32 / m).powf(0.8)), if lod == 0 && l.r0 >= 0.02 { 4 } else { 3 }, false);
            }
            _ => {
                if lod > 0 {
                    continue;
                }
                // twigs are thin: a three-sided stick through first, middle and last point is all that shows
                let pts = [l.pts[0], l.pts[(n - 1) / 2], l.pts[n - 1]];
                tb.tube(&pts, &|i| lerp(l.r0, l.r1, i as f32 / 2.0), 3, false);
            }
        }
    }
    let mut fb = MeshBuilder::new();
    fb.mat(if lod == 2 { st.far } else { st.leaf }, M_FOLIAGE, rgb(1.0, 1.0, 1.0), st.rough);
    // the middle of the crown: leaves are lit as part of that rounded mass as well as by their own facing
    let (mut lo, mut hi) = (Vec3::splat(1e9), Vec3::splat(-1e9));
    for s in &plan.sprigs {
        lo = lo.min(s.at);
        hi = hi.max(s.at);
    }
    let cc = (lo + hi) * 0.5;
    let cr = ((hi - lo) * 0.5).max(Vec3::splat(0.3));
    // coarser models keep a share of the sprigs and make each one larger
    let (every, grow) = [(1usize, 1.0f32), (5, 2.15), (13, 3.3)][lod];
    for (i, s) in plan.sprigs.iter().enumerate() {
        if i % every != 0 {
            continue;
        }
        let g = grow;
        let (len, width) = (s.len * g, s.width * g);
        let d = s.dir;
        let side = (s.side - d * s.side.dot(d)).normalize_or(perp(d));
        let mut nrm = side.cross(d).normalize();
        let mid = s.at + d * (len * 0.5);
        let out = ((mid - cc) / cr * Vec3::new(1.0, 0.8, 1.0) + Vec3::Y * 0.35).normalize_or(Vec3::Y);
        if nrm.dot(out) < 0.0 {
            nrm = -nrm;
        }
        let (u0, v0, us) = if lod == 2 { (0.0, 0.0, 1.0) } else { ((s.tile % 2) as f32 * 0.5, (s.tile / 2) as f32 * 0.5, 0.5) };
        let c = s.shade;
        fb.col = rgb(c, c, c * 0.96);
        let rows = 1;
        // the sprays that outline the crown are folded along the spine; the rest are plain cards
        let cols = if lod == 0 && st.fold > 0.0 && s.key { 2 } else { 1 };
        let base = fb.mesh.verts.len() as u32;
        for r in 0..=rows {
            let t = r as f32 / rows as f32;
            let spine = s.at + d * (len * t) - Vec3::Y * (s.sag * len * t * t);
            for q in 0..=cols {
                let x = q as f32 / cols as f32 * 2.0 - 1.0;
                let fold = if cols == 2 { -st.fold * width * x.abs() * (0.4 + 0.6 * t) } else { 0.0 };
                let p = spine + side * (width * 0.5 * x) + nrm * fold;
                let n = (nrm * 0.55 + out * 0.75 + side * (x * 0.3)).normalize();
                fb.wind = (lerp(70.0, 215.0, s.sway) + 40.0 * t) as u8;
                fb.v(p, n, Vec2::new(u0 + (0.5 + 0.5 * x) * us, v0 + (1.0 - t) * us));
            }
        }
        let w = cols as u32 + 1;
        for r in 0..rows as u32 {
            for q in 0..cols as u32 {
                let a = base + r * w + q;
                fb.quad_idx(a, a + 1, a + w + 1, a + w);
            }
        }
    }
    fb.wind = 0;
    let mut d = ModelDesc { opaque: tb.finish(), cutout: fb.finish() };
    bake_crown_light(&mut d);
    d
}

/// How much sky each part of the crown sees, through the rest of the crown: leaf area is gathered
/// into a coarse grid, and every vertex looks up through it in a few directions.
fn bake_crown_light(d: &mut ModelDesc) {
    if d.cutout.verts.is_empty() {
        return;
    }
    let (mut lo, mut hi) = (Vec3::splat(1e9), Vec3::splat(-1e9));
    for v in &d.cutout.verts {
        lo = lo.min(Vec3::from(v.pos));
        hi = hi.max(Vec3::from(v.pos));
    }
    let size = hi - lo;
    let cell = (size.max_element() / 28.0).max(0.2);
    let dims = [(size.x / cell) as usize + 2, (size.y / cell) as usize + 2, (size.z / cell) as usize + 2];
    let mut grid = vec![0.0f32; dims[0] * dims[1] * dims[2]];
    let at = |p: Vec3| -> Option<usize> {
        let q = (p - lo) / cell;
        if q.x < 0.0 || q.y < 0.0 || q.z < 0.0 {
            return None;
        }
        let (x, y, z) = (q.x as usize, q.y as usize, q.z as usize);
        if x >= dims[0] || y >= dims[1] || z >= dims[2] {
            return None;
        }
        Some((z * dims[1] + y) * dims[0] + x)
    };
    for t in d.cutout.idx.chunks(3) {
        let (a, b, c) = (Vec3::from(d.cutout.verts[t[0] as usize].pos), Vec3::from(d.cutout.verts[t[1] as usize].pos), Vec3::from(d.cutout.verts[t[2] as usize].pos));
        let area = (b - a).cross(c - a).length() * 0.5;
        // spread a big card over the cells it crosses
        for w in [(0.6, 0.2, 0.2), (0.2, 0.6, 0.2), (0.2, 0.2, 0.6)] {
            if let Some(i) = at(a * w.0 + b * w.1 + c * w.2) {
                grid[i] += area / 3.0 / (cell * cell * cell);
            }
        }
    }
    let dirs = [Vec3::Y, Vec3::new(0.7, 0.7, 0.0), Vec3::new(-0.7, 0.7, 0.0), Vec3::new(0.0, 0.7, 0.7), Vec3::new(0.0, 0.7, -0.7), Vec3::new(0.5, 0.5, 0.5), Vec3::new(-0.5, 0.5, -0.5)];
    let vis = |p: Vec3| -> f32 {
        let mut sum = 0.0;
        for dir in dirs {
            let dir = dir.normalize();
            let mut tau = 0.0;
            let mut t = cell * 0.9;
            for _ in 0..16 {
                match at(p + dir * t) {
                    Some(i) => tau += grid[i] * cell,
                    None => break,
                }
                t += cell;
            }
            // a sheet of leaves lets through about half of what falls on it
            sum += (-0.16 * tau).exp();
        }
        sum / dirs.len() as f32
    };
    for v in &mut d.cutout.verts {
        v.color[3] = (lerp(0.1, 1.0, vis(Vec3::from(v.pos))) * 255.0) as u8;
    }
    for v in &mut d.opaque.verts {
        let p = Vec3::from(v.pos);
        if p.y > lo.y {
            v.color[3] = (lerp(0.25, 1.0, vis(p)) * v.color[3] as f32) as u8;
        }
    }
}

fn white(_f: f32, _y: f32) -> [f32; 3] {
    [1.0, 1.0, 1.0]
}
fn birch_bark(_f: f32, y: f32) -> [f32; 3] {
    // dark, rough foot of the trunk
    let k = lerp(0.35, 1.0, saturate(y / 1.6));
    [k, k, k]
}
fn pine_bark(f: f32, _y: f32) -> [f32; 3] {
    // grey-brown below, orange and papery above
    let t = saturate((f - 0.35) / 0.3);
    [lerp(0.74, 1.0, t), lerp(0.72, 0.74, t), lerp(0.7, 0.55, t)]
}

fn spruce_plan(seed: u64, sapling: bool, sparse: f32) -> Plan {
    let mut rng = Rng::new(seed);
    let height = if sapling { rng.range(1.6, 3.4) } else { rng.range(16.0, 23.0) };
    let r0 = if sapling { 0.035 } else { rng.range(0.18, 0.26) };
    let lean = Vec3::new(rng.sf() * 0.02, 0.0, rng.sf() * 0.02);
    let axis = |y: f32| -> Vec3 { Vec3::new(0.0, y, 0.0) + lean * ((y / height).powi(2) * height) };
    let rings = if sapling { 8 } else { 20 };
    let mut limbs = vec![Limb { pts: (0..=rings).map(|i| axis(i as f32 / rings as f32 * (height + 0.3) - 0.3)).collect(), r0, r1: 0.012, order: 0, col: rgb(1.0, 1.0, 1.0) }];
    let mut sprigs = Vec::new();
    let crown_start = if sapling { 0.1 } else { rng.range(0.14, 0.3) };
    let whorls = if sapling { 10 } else { 30 };
    let max_len = if sapling { height * 0.36 } else { rng.range(3.1, 3.9) };
    // sprigs are sized against a grown tree's boughs
    let k = (max_len / 3.5).min(1.0);
    for w in 0..whorls {
        let f = (w as f32 + rng.f() * 0.6) / whorls as f32;
        let y = lerp(crown_start * height, height * 0.975, f);
        let prof = (1.0 - f).powf(0.8) * (0.55 + 0.45 * (f * 7.0).min(1.0));
        let len_base = max_len * prof + 0.3 * k;
        let phase = rng.range(0.0, 6.283);
        let count = 4 + rng.int(3) as usize;
        for b in 0..count {
            let ang = phase + b as f32 / count as f32 * 6.283 + rng.sf() * 0.45;
            let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
            let lat = Vec3::new(-ang.sin(), 0.0, ang.cos());
            let len = len_base * rng.range(0.62, 1.18);
            // lower boughs sag under their own weight and turn up at the tip; top ones reach for the light
            let lift = lerp(-0.1, 0.6, f.powf(1.6)) + rng.sf() * 0.1;
            let droop = lerp(0.5, 0.1, f) * rng.range(0.75, 1.3);
            let yb = y + rng.sf() * 0.3 * k;
            let o = axis(yb) + dir * 0.04;
            let pt = |s: f32| -> Vec3 { o + dir * (s * len) + Vec3::Y * (len * (lift * s - droop * s * s + 0.22 * droop * smoothstep(0.7, 1.0, s) * s)) };
            let pts: Vec<Vec3> = (0..=4).map(|i| pt(i as f32 / 4.0)).collect();
            limbs.push(Limb { pts: pts.clone(), r0: (lerp(0.05, 0.012, f) * k).max(0.004), r1: 0.003, order: 1, col: rgb(0.85, 0.78, 0.7) });
            let shade = lerp(0.8, 1.0, f.powf(0.6)) * rng.range(0.88, 1.08);
            // side branchlets, in pairs, lying in the plane of the bough
            let pairs = ((len / (0.3 * k.max(0.3))) as usize).max(2);
            for j in 0..pairs {
                let s = 0.1 + 0.9 * (j as f32 + rng.f() * 0.7) / pairs as f32;
                if rng.f() < sparse {
                    continue;
                }
                let (p, tan) = along(&pts, s.min(1.0));
                for sgn in [-1.0f32, 1.0] {
                    let l = ((len * 0.4 * (1.0 - 0.6 * s) + 0.28 * k) * rng.range(0.8, 1.2)).min(1.25);
                    let d = (tan * rng.range(0.5, 0.75) + lat * sgn * 0.75 - Vec3::Y * rng.range(0.02, 0.2)).normalize();
                    sprigs.push(Sprig { at: p - d * (l * 0.06), dir: d, side: d.cross(Vec3::Y + lat * sgn * 0.25).normalize(), len: l, width: l * 0.66, tile: (rng.int(2) + if j % 3 == 2 { 2 } else { 0 }) as u8 % 4, shade, sway: s, sag: 0.12, key: j % 2 == 0 });
                }
            }
            // the curtain: branchlets hanging below the bough (longest low in the crown)
            let hangs = ((len / (0.42 * k.max(0.3))) * (1.0 - f * 0.7)) as usize;
            for j in 0..hangs {
                let s = 0.18 + 0.8 * (j as f32 + rng.f()) / hangs as f32;
                if rng.f() < sparse {
                    continue;
                }
                let (p, tan) = along(&pts, s);
                let l = (len * 0.24 * (1.0 - 0.4 * s) + 0.3 * k) * rng.range(0.75, 1.25);
                let d = (-Vec3::Y * 0.9 + tan * 0.32 + lat * rng.sf() * 0.25).normalize();
                let roll = rng.range(0.0, 6.283);
                sprigs.push(Sprig { at: p, dir: d, side: rot_about(perp(d), d, roll), len: l, width: l * 0.6, tile: 2, shade: shade * 0.9, sway: s, sag: 0.0, key: false });
            }
            // the tip
            let (p, tan) = along(&pts, 0.93);
            let l = (0.75 * k).max(0.25) * rng.range(0.85, 1.15);
            sprigs.push(Sprig { at: p, dir: tan, side: tan.cross(Vec3::Y).normalize_or(lat), len: l, width: l * 0.7, tile: 3, shade, sway: 1.0, sag: 0.05, key: true });
        }
    }
    // the leader
    for j in 0..5 {
        let a = j as f32 * 1.3;
        let d = (Vec3::Y + Vec3::new(a.cos(), 0.0, a.sin()) * 0.35).normalize();
        let l = (0.8 * k).max(0.3);
        sprigs.push(Sprig { at: axis(height * 0.97 - 0.1 * j as f32 * k), dir: d, side: perp(d), len: l, width: l * 0.6, tile: 3, shade: 1.0, sway: 1.0, sag: 0.0, key: true });
    }
    Plan { limbs, sprigs, flare: if sapling { 0.2 } else { 0.55 } }
}

fn pine_plan(seed: u64) -> Plan {
    let mut rng = Rng::new(seed);
    let height = rng.range(17.0, 23.0);
    let r0 = rng.range(0.2, 0.27);
    let bend = Vec3::new(rng.sf() * 0.05, 0.0, rng.sf() * 0.05);
    let axis = |y: f32| -> Vec3 { Vec3::new(0.0, y, 0.0) + bend * ((y / height).powi(2) * height) + Vec3::new((y * 0.35).sin() * 0.08, 0.0, (y * 0.27).cos() * 0.08) };
    let mut limbs = vec![Limb { pts: (0..=22).map(|i| axis(i as f32 / 22.0 * (height + 0.3) - 0.3)).collect(), r0, r1: 0.05, order: 0, col: rgb(1.0, 1.0, 1.0) }];
    let mut sprigs = Vec::new();
    let tuft = |sprigs: &mut Vec<Sprig>, rng: &mut Rng, at: Vec3, dir: Vec3, shade: f32, sway: f32, key: bool| {
        let n = 3;
        let roll0 = rng.range(0.0, 3.14);
        for k in 0..n {
            let side = rot_about(perp(dir), dir, roll0 + k as f32 * 1.047 + rng.sf() * 0.3);
            let d = (dir + side.cross(dir) * rng.sf() * 0.3 + Vec3::Y * 0.22).normalize();
            let l = rng.range(0.85, 1.15);
            sprigs.push(Sprig { at: at - d * 0.3, dir: d, side, len: l, width: l, tile: rng.int(4) as u8, shade: shade * rng.range(0.9, 1.08), sway, sag: 0.0, key: key && k == 0 });
        }
    };
    let crown0 = rng.range(0.52, 0.66);
    let branches = 15;
    for k in 0..branches {
        let f = (k as f32 + rng.f() * 0.7) / branches as f32;
        let y = lerp(crown0 * height, height * 0.97, f);
        let ang = k as f32 * 2.4 + rng.sf() * 0.5;
        let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
        let lat = Vec3::new(-ang.sin(), 0.0, ang.cos());
        let len = lerp(5.0, 1.7, f.powf(1.2)) * rng.range(0.75, 1.15);
        let rise = lerp(0.12, 0.8, f) + rng.sf() * 0.1;
        let o = axis(y);
        // a pine limb is crooked: it changes its mind at every fork
        let mut pts = vec![o];
        let mut kink = Vec3::ZERO;
        for i in 1..=7 {
            let s = i as f32 / 7.0;
            kink += (lat * rng.sf() + Vec3::Y * rng.sf() * 0.6) * 0.07 * len;
            pts.push(o + dir * (s * len) + Vec3::Y * (rise * s * len * (0.6 + 0.4 * s)) + kink * s);
        }
        let br = lerp(0.1, 0.035, f) * (height / 20.0);
        limbs.push(Limb { pts: pts.clone(), r0: br, r1: 0.012, order: 1, col: rgb(1.0, 0.72, 0.5) });
        let shade = lerp(0.82, 1.0, f);
        let forks = 3 + rng.int(3) as usize;
        for j in 0..forks {
            let s = 0.32 + 0.6 * (j as f32 + rng.f() * 0.6) / forks as f32;
            let (p, tan) = along(&pts, s);
            let sgn = if j % 2 == 0 { 1.0 } else { -1.0 };
            let d = (tan * 0.6 + lat * sgn * rng.range(0.5, 0.95) + Vec3::Y * rng.range(0.15, 0.5)).normalize();
            let l = len * rng.range(0.22, 0.4) * (1.0 - 0.35 * s) + 0.35;
            let mid = p + d * (l * 0.5) + Vec3::Y * 0.05 * l + lat * rng.sf() * 0.06;
            let end = p + d * l + Vec3::Y * 0.18 * l;
            limbs.push(Limb { pts: vec![p, mid, end], r0: br * (1.0 - 0.6 * s) * 0.55 + 0.008, r1: 0.006, order: 2, col: rgb(1.0, 0.72, 0.5) });
            tuft(&mut sprigs, &mut rng, end, (end - mid).normalize(), shade, s, true);
            tuft(&mut sprigs, &mut rng, mid, (d + Vec3::Y * 0.5).normalize(), shade * 0.94, s * 0.7, false);
        }
        let (e, tan) = along(&pts, 1.0);
        tuft(&mut sprigs, &mut rng, e, tan, shade, 1.0, true);
        let (e2, tan2) = along(&pts, 0.8);
        tuft(&mut sprigs, &mut rng, e2 + Vec3::Y * 0.1, (tan2 + Vec3::Y * 0.6).normalize(), shade, 0.8, false);
    }
    for _ in 0..3 {
        let d = (Vec3::Y + Vec3::new(rng.sf(), 0.0, rng.sf()) * 0.5).normalize();
        tuft(&mut sprigs, &mut rng, axis(height) + d * 0.2, d, 1.0, 1.0, true);
    }
    Plan { limbs, sprigs, flare: 0.4 }
}

/// Birch and its kin: a slender trunk, steep boughs that arch over, thin twigs. `weep` (0..1) is how
/// far the twigs hang (birch) rather than stand out (aspen).
fn broadleaf_plan(seed: u64, weep: f32, sprig_len: f32) -> Plan {
    let mut rng = Rng::new(seed);
    let height = rng.range(12.5, 17.5);
    let r0 = rng.range(0.12, 0.17);
    let bend = Vec3::new(rng.sf() * 0.09, 0.0, rng.sf() * 0.09);
    let wob = rng.range(0.0, 6.28);
    let axis = |y: f32| -> Vec3 { Vec3::new(0.0, y, 0.0) + bend * ((y / height).powi(2) * height) + Vec3::new((y * 0.4 + wob).sin() * 0.12, 0.0, (y * 0.31 + wob).cos() * 0.12) };
    let mut limbs = vec![Limb { pts: (0..=24).map(|i| axis(i as f32 / 24.0 * (height + 0.3) - 0.3)).collect(), r0, r1: 0.02, order: 0, col: rgb(1.0, 1.0, 1.0) }];
    let mut sprigs = Vec::new();
    let crown0 = rng.range(0.3, 0.42);
    let branches = 24;
    let twig_col = rgb(0.36, 0.3, 0.27);
    for k in 0..branches {
        let f = (k as f32 + rng.f() * 0.8) / branches as f32;
        let y = lerp(crown0 * height, height * 0.96, f);
        let ang = k as f32 * 2.4 + rng.sf() * 0.6;
        let dir = Vec3::new(ang.cos(), 0.0, ang.sin());
        let lat = Vec3::new(-ang.sin(), 0.0, ang.cos());
        let len = lerp(4.3, 1.3, f.powf(1.3)) * rng.range(0.75, 1.2);
        let rise = lerp(0.85, 1.5, f) + rng.sf() * 0.15;
        let o = axis(y);
        let swerve = rng.sf() * 0.25;
        let pt = |s: f32| -> Vec3 { o + dir * (len * (s - 0.12 * s * s)) + lat * (swerve * len * s * s) + Vec3::Y * (len * (rise * s - (0.45 + 0.55 * weep) * s * s * s)) };
        let pts: Vec<Vec3> = (0..=8).map(|i| pt(i as f32 / 8.0)).collect();
        let br = lerp(0.065, 0.022, f) * (height / 15.0);
        limbs.push(Limb { pts: pts.clone(), r0: br, r1: 0.006, order: 1, col: if br > 0.04 { rgb(0.9, 0.9, 0.88) } else { twig_col } });
        let shade = lerp(0.84, 1.0, f) * rng.range(0.92, 1.06);
        let leaf = |sprigs: &mut Vec<Sprig>, rng: &mut Rng, at: Vec3, tan: Vec3, sway: f32, key: bool| {
            let l = sprig_len * rng.range(0.8, 1.25);
            let d = (tan * (0.75 - 0.35 * weep) - Vec3::Y * (0.15 + 0.75 * weep) + Vec3::new(rng.sf(), rng.sf() * 0.4, rng.sf()) * 0.45).normalize();
            let roll = rng.range(0.0, 6.283);
            sprigs.push(Sprig { at, dir: d, side: rot_about(perp(d), d, roll), len: l, width: l * 0.82, tile: rng.int(4) as u8, shade: shade * rng.range(0.88, 1.1), sway, sag: 0.1 + 0.2 * weep, key });
        };
        // twigs off the bough, each strung with sprays of leaves
        let twigs = 5 + (len * 2.1) as usize;
        for j in 0..twigs {
            let s = 0.28 + 0.7 * (j as f32 + rng.f() * 0.7) / twigs as f32;
            let (p, tan) = along(&pts, s);
            let sgn = if j % 2 == 0 { 1.0 } else { -1.0 };
            let d0 = (tan * 0.55 + lat * sgn * rng.range(0.5, 1.0) + Vec3::Y * rng.range(-0.1, 0.35)).normalize();
            let l = rng.range(0.8, 1.7) * (1.0 - 0.3 * s);
            // it sets off sideways and then gives in to gravity
            let tp: Vec<Vec3> = (0..=4).map(|i| {
                let t = i as f32 / 4.0;
                p + d0 * (l * (t - 0.25 * weep * t * t)) - Vec3::Y * (l * (0.25 + 0.75 * weep) * t * t * 0.8)
            }).collect();
            limbs.push(Limb { pts: tp.clone(), r0: 0.012, r1: 0.004, order: 2, col: twig_col });
            let n = 6 + rng.int(4) as usize;
            for q in 0..n {
                let t = 0.12 + 0.88 * (q as f32 + rng.f() * 0.6) / n as f32;
                let (a, tt) = along(&tp, t.min(1.0));
                leaf(&mut sprigs, &mut rng, a, tt, 0.5 + 0.5 * s, q == n - 1);
            }
        }
        for q in 0..9 {
            let (a, tt) = along(&pts, 0.3 + 0.7 * q as f32 / 8.0);
            leaf(&mut sprigs, &mut rng, a, tt, 1.0, q % 3 == 2);
        }
    }
    for _ in 0..6 {
        let a = axis(height * rng.range(0.93, 1.0));
        let l = sprig_len * 1.1;
        let d = (Vec3::Y * 0.6 + Vec3::new(rng.sf(), 0.0, rng.sf())).normalize();
        sprigs.push(Sprig { at: a, dir: d, side: perp(d), len: l, width: l * 0.8, tile: rng.int(4) as u8, shade: 1.0, sway: 1.0, sag: 0.2, key: true });
    }
    Plan { limbs, sprigs, flare: 0.35 }
}

/// Rowan: a small understorey tree of several stems.
fn rowan_plan(seed: u64) -> Plan {
    let mut rng = Rng::new(seed);
    let height = rng.range(3.4, 5.2);
    let mut limbs = Vec::new();
    let mut sprigs = Vec::new();
    let stems = 3;
    for k in 0..stems {
        let ang = k as f32 / stems as f32 * 6.283 + rng.sf() * 0.6;
        let lean = rng.range(0.12, 0.3);
        let top = Vec3::new(ang.cos() * lean * height, height * rng.range(0.75, 1.0), ang.sin() * lean * height);
        let pts: Vec<Vec3> = (0..=8).map(|i| {
            let t = i as f32 / 8.0;
            Vec3::new(0.0, -0.2, 0.0).lerp(top, t) + Vec3::new(top.x, 0.0, top.z) * (0.25 * (t * (1.0 - t)))
        }).collect();
        limbs.push(Limb { pts: pts.clone(), r0: if k == 0 { 0.055 } else { 0.042 }, r1: 0.008, order: if k == 0 { 0 } else { 1 }, col: rgb(0.8, 0.75, 0.7) });
        let n = 7;
        for j in 0..n {
            let s = 0.35 + 0.65 * (j as f32 + rng.f() * 0.5) / n as f32;
            let (p, tan) = along(&pts, s);
            let a2 = rng.range(0.0, 6.283);
            let d0 = (tan * 0.5 + Vec3::new(a2.cos(), 0.25, a2.sin())).normalize();
            let l = rng.range(0.6, 1.2);
            let tp = vec![p, p + d0 * (l * 0.5) + Vec3::Y * 0.04, p + d0 * l - Vec3::Y * 0.06];
            limbs.push(Limb { pts: tp.clone(), r0: 0.012, r1: 0.004, order: 2, col: rgb(0.6, 0.5, 0.42) });
            for q in 0..4 {
                let (a, tt) = along(&tp, 0.3 + 0.7 * q as f32 / 3.0);
                let l2 = rng.range(0.5, 0.75);
                let d = (tt * 0.6 + Vec3::new(rng.sf(), rng.sf() * 0.5 - 0.1, rng.sf()) * 0.7).normalize();
                sprigs.push(Sprig { at: a, dir: d, side: rot_about(perp(d), d, rng.range(0.0, 6.28)), len: l2, width: l2 * 0.9, tile: rng.int(4) as u8, shade: rng.range(0.88, 1.08), sway: s, sag: 0.15, key: q == 3 });
            }
        }
    }
    Plan { limbs, sprigs, flare: 0.0 }
}

fn spruce(seed: u64, lod: usize, sapling: bool) -> ModelDesc {
    let st = Style { bark: L_BARK_SPRUCE, bark_scale: 0.7, leaf: L_SPRUCE, rough: 0.55, trunk_col: white, fold: 0.16, far: L_SPRUCE_FAR };
    build(&spruce_plan(seed, sapling, 0.0), &st, lod)
}

fn pine(seed: u64, lod: usize) -> ModelDesc {
    let st = Style { bark: L_BARK_PINE, bark_scale: 0.6, leaf: L_PINE, rough: 0.5, trunk_col: pine_bark, fold: 0.22, far: L_PINE_FAR };
    build(&pine_plan(seed), &st, lod)
}

fn birch(seed: u64, lod: usize) -> ModelDesc {
    let st = Style { bark: L_BARK_BIRCH, bark_scale: 0.8, leaf: L_BIRCH, rough: 0.5, trunk_col: birch_bark, fold: 0.12, far: L_BIRCH_FAR };
    build(&broadleaf_plan(seed, 0.7, 0.8), &st, lod)
}

/// The drawn bush is no longer placed (scanned shrubs stand in for it) but keeps its slot in the table.
fn bush(seed: u64, lod: usize) -> ModelDesc {
    let st = Style { bark: L_BARK_SPRUCE, bark_scale: 0.9, leaf: L_BUSH, rough: 0.5, trunk_col: white, fold: 0.1, far: L_BIRCH_FAR };
    build(&rowan_plan(seed + 40), &st, lod)
}

fn dead_tree(seed: u64, lod: usize) -> ModelDesc {
    let mut rng = Rng::new(seed);
    let height = rng.range(7.0, 13.0);
    let mut tb = MeshBuilder::new();
    tb.detail = 1;
    tb.mat(L_BARK_SPRUCE, M_DEFAULT, rgb(0.75, 0.72, 0.7), 0.0);
    tb.uv_scale = 0.7;
    let bend = Vec3::new(rng.sf() * 0.1, 0.0, rng.sf() * 0.1);
    let axis = |y: f32| -> Vec3 { Vec3::new(0.0, y, 0.0) + bend * ((y / height).powi(2) * height) };
    let trings = [10, 6, 4][lod];
    let path: Vec<Vec3> = (0..=trings).map(|i| axis(i as f32 / trings as f32 * height - 0.3)).collect();
    trunk(&mut tb, &path, 0.2, 0.05, [14, 8, 4][lod], 0.5);
    let branches = [12, 7, 0][lod];
    for k in 0..branches {
        let f = (k as f32 + rng.f()) / branches as f32;
        let y = lerp(0.3 * height, height * 0.95, f);
        let ang = k as f32 * 2.4 + rng.sf();
        let dir = Vec3::new(ang.cos(), rng.range(-0.2, 0.3), ang.sin()).normalize();
        let len = rng.range(0.6, 2.4) * (1.0 - f * 0.5);
        let o = axis(y);
        let bp = [o, o + dir * len * 0.5 + Vec3::Y * -0.05, o + dir * len + Vec3::Y * rng.range(-0.3, 0.1)];
        tb.tube(&bp, &|i| 0.045 * (1.0 - i as f32 / 2.6), 4, false);
    }
    ModelDesc { opaque: tb.finish(), cutout: Mesh::default() }
}

fn recolor(m: &mut Mesh, k: [f32; 3]) {
    for v in &mut m.verts {
        for c in 0..3 {
            v.color[c] = (v.color[c] as f32 * k[c]).min(255.0) as u8;
        }
    }
}
fn rescale(d: &mut ModelDesc, xz: f32, y: f32) {
    for m in [&mut d.opaque, &mut d.cutout] {
        for v in &mut m.verts {
            v.pos = [v.pos[0] * xz, v.pos[1] * y, v.pos[2] * xz];
        }
    }
}

/// Larch: the spruce's skeleton with light, airy needle sprays.
fn larch(seed: u64, lod: usize) -> ModelDesc {
    let st = Style { bark: L_BARK_SPRUCE, bark_scale: 0.7, leaf: L_LARCH, rough: 0.55, trunk_col: white, fold: 0.16, far: L_LARCH };
    let mut d = build(&spruce_plan(seed + 900, false, 0.3), &st, lod);
    recolor(&mut d.opaque, [1.05, 0.95, 0.85]);
    rescale(&mut d, 1.12, 1.08);
    d
}

/// Siberian stone pine ("cedar"): broader and darker than the Scots pine.
fn cedar(seed: u64, lod: usize) -> ModelDesc {
    let mut d = pine(seed + 700, lod);
    recolor(&mut d.cutout, [0.78, 0.92, 0.84]);
    recolor(&mut d.opaque, [0.72, 0.74, 0.78]);
    rescale(&mut d, 1.3, 0.8);
    d
}

/// Aspen: round leaves that stand out from the twigs, a grey-green trunk.
fn aspen(seed: u64, lod: usize) -> ModelDesc {
    let st = Style { bark: L_BARK_BIRCH, bark_scale: 0.8, leaf: L_BUSH, rough: 0.45, trunk_col: birch_bark, fold: 0.1, far: L_BIRCH_FAR };
    let mut d = build(&broadleaf_plan(seed + 300, 0.2, 0.78), &st, lod);
    recolor(&mut d.opaque, [0.62, 0.7, 0.56]);
    rescale(&mut d, 0.92, 1.12);
    d
}

/// Rowan: a small understorey tree with bunches of red berries.
fn rowan(seed: u64, lod: usize) -> ModelDesc {
    let st = Style { bark: L_BARK_SPRUCE, bark_scale: 0.9, leaf: L_ROWAN, rough: 0.5, trunk_col: white, fold: 0.1, far: L_ROWAN };
    build(&rowan_plan(seed + 1300), &st, lod)
}

/// models[species][variant][lod]
pub fn build_all() -> Vec<Vec<Vec<ModelDesc>>> {
    let species: Vec<Box<dyn Fn(u64, usize) -> ModelDesc + Sync>> = vec![
        Box::new(|s, l| spruce(s, l, false)),
        Box::new(pine),
        Box::new(birch),
        Box::new(|s, l| spruce(s + 500, l, true)),
        Box::new(bush),
        Box::new(dead_tree),
        Box::new(larch),
        Box::new(cedar),
        Box::new(aspen),
        Box::new(rowan),
    ];
    let mut out = Vec::new();
    for (si, f) in species.iter().enumerate() {
        let mut variants = Vec::new();
        for v in 0..3u64 {
            let mut lods = Vec::new();
            for lod in 0..3 {
                lods.push(f(si as u64 * 100 + v * 7 + 1, lod));
            }
            if v == 0 && std::env::var("DIRT_STATS").is_ok() {
                eprintln!("tree species {si}: triangles per level {:?} (wood {:?})", lods.iter().map(|d: &ModelDesc| (d.opaque.idx.len() + d.cutout.idx.len()) / 3).collect::<Vec<_>>(), lods.iter().map(|d: &ModelDesc| d.opaque.idx.len() / 3).collect::<Vec<_>>());
            }
            variants.push(lods);
        }
        out.push(variants);
    }
    out
}

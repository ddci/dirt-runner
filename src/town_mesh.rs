//! The parts of the town that are built in place, in world coordinates: the asphalt, the kerbs and
//! pavements, the heating main on its supports, and the service wires from the poles to the houses.
use crate::mesh::*;
use crate::render::ModelDesc;
use crate::texgen::*;
use crate::town::*;
use crate::util::*;
use crate::world::*;
use glam::{Mat4, Vec2, Vec3};

pub struct WorldMesh {
    pub lods: Vec<ModelDesc>,
    pub lod_dist: [f32; 2],
    pub max_dist: f32,
    pub shadow_dist: f32,
}

fn desc(b: MeshBuilder) -> ModelDesc {
    ModelDesc { opaque: b.finish(), cutout: Mesh::default() }
}

/// A block with a flat top and chamfered top edges, open underneath: kerb stones, paving slabs, steps.
/// `c` is the centre of the top face.
pub fn slab(b: &mut MeshBuilder, c: Vec3, hx: f32, hz: f32, thick: f32, bev: f32) {
    let (ix, iz) = (hx - bev, hz - bev);
    let t = |x: f32, z: f32| c + Vec3::new(x, 0.0, z);
    let m = |x: f32, z: f32| c + Vec3::new(x, -bev, z);
    let l = |x: f32, z: f32| c + Vec3::new(x, -thick, z);
    b.quad(t(-ix, iz), t(ix, iz), t(ix, -iz), t(-ix, -iz));
    // chamfers, then the sides
    for (a, d, e, f) in [((-ix, iz), (ix, iz), (hx, hz), (-hx, hz)), ((ix, -iz), (-ix, -iz), (-hx, -hz), (hx, -hz)), ((ix, iz), (ix, -iz), (hx, -hz), (hx, hz)), ((-ix, -iz), (-ix, iz), (-hx, hz), (-hx, -hz))] {
        b.quad(m(f.0, f.1), m(e.0, e.1), t(d.0, d.1), t(a.0, a.1));
        b.quad(l(f.0, f.1), l(e.0, e.1), m(e.0, e.1), m(f.0, f.1));
    }
}

/// One stretch of a street's asphalt: a skin over the ground, `ds` by `dt` metres to a face.
fn asphalt(world: &World, si: usize, sa: f32, sb: f32, ds: f32, dt: f32) -> ModelDesc {
    let st = &world.town.streets[si];
    let len = st.path.length();
    let mut b = MeshBuilder::new();
    b.mat(L_ASPHALT, M_STREET, [255; 4], 0.0);
    let rows = ((sb - sa) / ds).round().max(1.0) as usize;
    let inner = ((2.0 * (st.half - 0.5)) / dt).round().max(2.0) as usize;
    let ncol = inner + 5;
    let base = b.mesh.verts.len() as u32;
    for r in 0..=rows {
        let s = sa + (sb - sa) * r as f32 / rows as f32;
        let (c, tan) = st.path.at(s);
        let nrm = Vec2::new(-tan.y, tan.x);
        // a side street opens out where it meets the main one, and there it lies just under it
        let mouth = if si > 0 { 1.0 - smoothstep(st.s0, st.s0 + 4.0, s) } else { 0.0 };
        let half = st.half + 2.3 * mouth * mouth;
        let kerb_l = si == 0 && s > st.pave.0 && s < st.pave.1;
        let kerb_r = si == 0 && st.kerb_r.iter().any(|(a, e)| s > *a && s < *e);
        let ends = (if st.ragged[0] { lerp(0.22, 1.0, smoothstep(0.0, 10.0, s - st.s0)) } else { 1.0 }).min(if st.ragged[1] { lerp(0.22, 1.0, smoothstep(0.0, 10.0, len - s)) } else { 1.0 });
        for k in 0..ncol {
            // columns: beyond the edge, the edge, half a metre inside it, then evenly across
            let (t, mut cov): (f32, f32) = match k {
                0 => (-(half + if kerb_r { 0.3 } else { 0.55 }), 0.0),
                1 => (-half, if kerb_r { 1.0 } else { 0.5 }),
                _ if k == ncol - 2 => (half, if kerb_l { 1.0 } else { 0.5 }),
                _ if k == ncol - 1 => (half + 0.55, if kerb_l { 1.0 } else { 0.0 }),
                _ => (lerp(-(half - 0.5), half - 0.5, (k - 2) as f32 / inner as f32), 1.0),
            };
            cov = cov.min(ends);
            let p = c + nrm * t;
            let e = 0.4;
            let hgt = |x: f32, z: f32| world.base_h(x, z);
            let y = hgt(p.x, p.y) + ASPHALT_LIFT - if si > 0 { 0.012 * (1.0 - smoothstep(st.s0, st.s0 + 1.5, s)) } else { 0.0 };
            let n = Vec3::new(hgt(p.x - e, p.y) - hgt(p.x + e, p.y), 2.0 * e, hgt(p.x, p.y - e) - hgt(p.x, p.y + e)).normalize();
            let edge = saturate((t.abs() - (half - 1.3)) / 1.3);
            let line = if si == 0 && s > st.pave.0 + 3.0 && s < st.pave.1 - 3.0 { 255 } else { 0 };
            b.col = [(edge * 255.0) as u8, line, 255, (saturate(cov) * 255.0) as u8];
            b.v(Vec3::new(p.x, y, p.y), n, Vec2::new(s, t) / 4.04);
        }
    }
    let w = ncol as u32;
    for r in 0..rows as u32 {
        for k in 0..w - 1 {
            let a = base + r * w + k;
            b.quad_idx(a, a + 1, a + w + 1, a + w);
        }
    }
    desc(b)
}

/// Kerb stones and the slab pavement behind them, for a run of deck segments.
fn paving(decks: &[DeckSeg], lod: usize) -> ModelDesc {
    let mut b = MeshBuilder::new();
    for d in decks {
        let m = Mat4::from_translation(Vec3::new(d.c.x, d.top, d.c.y)) * Mat4::from_rotation_y(d.yaw) * Mat4::from_rotation_z(d.slope.atan());
        let mut rng = Rng::new(9100 + ((d.c.x * 13.0 + d.c.y * 7.0).abs() as u64));
        b.with(m, |b| {
            let (hx, hz) = (d.half.x, d.half.y);
            // the road is on the -z side of a paved stretch, on the +z side of a kerb that stands alone
            let rs = if d.kind == 0 { -1.0 } else { 1.0 };
            let zk = rs * (hz - KERB_W * 0.5);
            if lod > 0 {
                b.mat(L_CONCRETE, M_DEFAULT, rgb(0.72, 0.71, 0.68), 0.0);
                b.uv_scale = 0.5;
                slab(b, Vec3::new(0.0, -0.01, zk), hx, KERB_W * 0.5, 0.3, 0.015);
                if d.kind == 0 {
                    b.mat(L_CRACKED, M_DEFAULT, rgb(0.74, 0.73, 0.7), 0.0);
                    b.quad(Vec3::new(-hx, -0.012, hz), Vec3::new(hx, -0.012, hz), Vec3::new(hx, -0.012, -hz + KERB_W), Vec3::new(-hx, -0.012, -hz + KERB_W));
                    b.mat(L_DIRT, M_DEFAULT, rgb(0.75, 0.7, 0.62), 0.0);
                    b.quad(Vec3::new(-hx, -0.4, hz), Vec3::new(hx, -0.4, hz), Vec3::new(hx, -0.012, hz), Vec3::new(-hx, -0.012, hz));
                }
                return;
            }
            // kerb stones a metre long: sunk, tipped, one missing here and there
            let n = (2.0 * hx).round().max(1.0) as usize;
            let l = 2.0 * hx / n as f32;
            for k in 0..n {
                let x = -hx + (k as f32 + 0.5) * l;
                if rng.chance(if d.kind == 0 { 0.03 } else { 0.16 }) {
                    continue;
                }
                let g = rng.range(0.6, 0.92);
                b.mat(L_CONCRETE, M_DEFAULT, rgb(g, g * 0.985, g * 0.95), 0.0);
                b.uv_scale = 0.6;
                b.uv_off = Vec2::new(rng.f() * 3.0, rng.f() * 3.0);
                let sink = if rng.chance(0.25) { rng.range(0.02, 0.07) } else { rng.range(0.0, 0.015) };
                let tip = Mat4::from_rotation_x(rng.sf() * if d.kind == 0 { 0.05 } else { 0.14 }) * Mat4::from_rotation_y(rng.sf() * 0.02) * Mat4::from_rotation_z(rng.sf() * 0.025);
                b.with(Mat4::from_translation(Vec3::new(x, -sink, zk)) * tip, |b| slab(b, Vec3::ZERO, l * 0.5 - rng.range(0.004, 0.02), KERB_W * 0.5, 0.34, 0.022));
            }
            if d.kind != 0 {
                b.uv_off = Vec2::ZERO;
                return;
            }
            // the bed of sand the slabs lie on, and its edge at the back
            b.uv_off = Vec2::ZERO;
            b.mat(L_DIRT, M_DEFAULT, rgb(0.78, 0.72, 0.62), 0.0);
            b.uv_scale = 0.4;
            let (z0, z1) = (-hz + KERB_W, hz);
            b.quad(Vec3::new(-hx, -0.05, z1), Vec3::new(hx, -0.05, z1), Vec3::new(hx, -0.05, z0), Vec3::new(-hx, -0.05, z0));
            b.quad(Vec3::new(-hx, -0.45, z1 + 0.25), Vec3::new(hx, -0.45, z1 + 0.25), Vec3::new(hx, -0.05, z1), Vec3::new(-hx, -0.05, z1));
            // slabs half a metre square: no two the same grey, some tipped, some gone
            let nx = (2.0 * hx / 0.5).round().max(1.0) as usize;
            let nz = 4;
            let (sx, sz) = (2.0 * hx / nx as f32, (z1 - z0) / nz as f32);
            for i in 0..nx {
                for j in 0..nz {
                    if rng.chance(0.035) {
                        continue;
                    }
                    let g = rng.range(0.7, 0.9) * if rng.chance(0.12) { 0.82 } else { 1.0 };
                    // (a few slabs were replaced later with plain cast ones: greyer, but as dirty as their neighbours)
                    let cast = rng.chance(0.14);
                    let g = if cast { g * 0.56 } else { g };
                    b.mat(if cast { L_CONCRETE } else { L_CRACKED }, M_DEFAULT, rgb(g, g * 0.985, g * 0.95), 0.0);
                    b.uv_scale = 0.5;
                    b.uv_off = Vec2::new(rng.f() * 4.0, rng.f() * 4.0);
                    let c = Vec3::new(-hx + (i as f32 + 0.5) * sx, -rng.range(0.0, 0.016), z0 + (j as f32 + 0.5) * sz);
                    let tip = if rng.chance(0.3) { Mat4::from_rotation_x(rng.sf() * 0.035) * Mat4::from_rotation_z(rng.sf() * 0.035) } else { Mat4::IDENTITY };
                    b.with(Mat4::from_translation(c) * tip, |b| slab(b, Vec3::ZERO, sx * 0.5 - 0.007, sz * 0.5 - 0.007, 0.06, 0.008));
                }
            }
            b.uv_off = Vec2::ZERO;
        });
    }
    desc(b)
}

/// Round the corners of a polyline: each sharp one becomes a short arc.
fn round_corners(pts: &[Vec3], r: f32, n: usize) -> Vec<Vec3> {
    let mut out = vec![pts[0]];
    for i in 1..pts.len() - 1 {
        let (a, p, c) = (pts[i - 1], pts[i], pts[i + 1]);
        let (din, dout) = ((p - a).normalize_or_zero(), (c - p).normalize_or_zero());
        if din.dot(dout) > 0.96 {
            out.push(p);
            continue;
        }
        let rr = r.min((p - a).length() * 0.45).min((c - p).length() * 0.45);
        let (p0, p1) = (p - din * rr, p + dout * rr);
        for k in 0..=n {
            let t = k as f32 / n as f32;
            out.push(p0 * (1.0 - t) * (1.0 - t) + p * 2.0 * t * (1.0 - t) + p1 * t * t);
        }
    }
    out.push(*pts.last().unwrap());
    out
}

/// The heating main: two pipes lagged and wrapped in tin, on concrete sleepers, over the lane on an arch.
fn pipes(world: &World, lod: usize) -> ModelDesc {
    let plan = &world.town;
    let mut b = MeshBuilder::new();
    b.detail = if lod == 0 { 2 } else { 1 };
    let gh = |p: Vec2| world.base_h(p.x, p.y);
    // where the line runs, on the ground
    let seg_len: Vec<f32> = plan.pipe.windows(2).map(|w| (w[1] - w[0]).length()).collect();
    let total: f32 = seg_len.iter().sum();
    let at = |along: f32| -> Vec2 {
        let mut a = along.clamp(0.0, total);
        for (k, l) in seg_len.iter().enumerate() {
            if a <= *l || k == seg_len.len() - 1 {
                return plan.pipe[k].lerp(plan.pipe[k + 1], (a / l).min(1.0));
            }
            a -= l;
        }
        plan.pipe[0]
    };
    const LOW: f32 = 0.8;
    const HIGH: f32 = 4.9;
    let mut marks: Vec<f32> = vec![0.0, total, plan.arch.0, plan.arch.1];
    let mut acc = 0.0;
    for l in &seg_len {
        acc += l;
        marks.push(acc);
    }
    let mut a = 2.0;
    while a < total {
        marks.push(a);
        a += 2.0;
    }
    marks.sort_by(|x, y| x.total_cmp(y));
    marks.dedup_by(|x, y| (*x - *y).abs() < 0.3 && *x != plan.arch.0 && *x != plan.arch.1 && *y != plan.arch.0 && *y != plan.arch.1);
    let mut key: Vec<Vec3> = Vec::new();
    for &a in &marks {
        let p = at(a);
        let g = gh(p);
        if a == plan.arch.0 {
            key.push(Vec3::new(p.x, g + LOW, p.y));
            key.push(Vec3::new(p.x, g + HIGH, p.y));
        } else if a == plan.arch.1 {
            key.push(Vec3::new(p.x, g + HIGH, p.y));
            key.push(Vec3::new(p.x, g + LOW, p.y));
        } else {
            key.push(Vec3::new(p.x, g + if a > plan.arch.0 && a < plan.arch.1 { HIGH } else { LOW }, p.y));
        }
    }
    // at the far end the pipes turn down into a chamber in the ground
    let end = *key.last().unwrap();
    let back = (key[key.len() - 2] - end).normalize();
    key.push(end - back * 0.7);
    key.push(end - back * 0.7 - Vec3::Y * 1.2);
    let line = round_corners(&key, 0.55, if lod == 0 { 5 } else { 2 });
    // across the line, level with the ground: the two pipes lie side by side
    let mut side = Vec::with_capacity(line.len());
    let mut last = Vec3::Z;
    for i in 0..line.len() {
        let t = (line[(i + 1).min(line.len() - 1)] - line[i.saturating_sub(1)]).normalize_or_zero();
        let h = Vec3::new(t.x, 0.0, t.z);
        if h.length() > 0.5 {
            last = Vec3::Y.cross(h.normalize());
        }
        side.push(last);
    }
    let mut arc = vec![0.0f32; line.len()];
    for i in 1..line.len() {
        arc[i] = arc[i - 1] + (line[i] - line[i - 1]).length();
    }
    const R: f32 = 0.2;
    for (pk, off) in [-0.27f32, 0.27].iter().enumerate() {
        let pts: Vec<Vec3> = line.iter().zip(side.iter()).map(|(p, s)| *p + *s * *off).collect();
        // stretches where the tin has gone and the lagging hangs out are drawn on their own
        let torn = |i: usize| -> bool { lod == 0 && h01(hash2i((arc[i] / 1.6) as i32, pk as i32, 4411)) < 0.11 && line[i].y - gh(Vec2::new(line[i].x, line[i].z)) < 1.2 };
        let mut i = 0;
        while i + 1 < pts.len() {
            let t0 = torn(i);
            let mut j = i + 1;
            while j + 1 < pts.len() && torn(j) == t0 {
                j += 1;
            }
            if t0 {
                b.mat(L_CANVAS, M_DEFAULT, rgb(0.62, 0.5, 0.3), 0.95);
                b.uv_scale = 1.2;
                b.tube(&pts[i..=j], &|k| R - 0.035 + 0.012 * ((k * 7 + pk) % 3) as f32, 9, false);
            } else {
                let g = 0.47 + 0.12 * h01(hash2i(i as i32, pk as i32, 4413));
                b.mat(L_PAINT, M_DEFAULT, rgb(g, g * 1.01, g * 1.02), 0.38);
                b.uv_scale = 0.8;
                b.tube(&pts[i..=j], &|_| R, 10, false);
            }
            i = j;
        }
        if lod > 0 {
            continue;
        }
        // the seams of the tin: a raised band every metre, a few of them rusted through
        let mut next = 0.5;
        for i in 1..pts.len() {
            while next < arc[i] {
                let f = (next - arc[i - 1]) / (arc[i] - arc[i - 1]).max(1e-4);
                let c = pts[i - 1].lerp(pts[i], f);
                let d = (pts[i] - pts[i - 1]).normalize_or_zero();
                let rusty = h01(hash2i((next * 10.0) as i32, pk as i32, 4417)) < 0.3;
                if rusty {
                    b.mat(L_RUST, M_DEFAULT, rgb(0.5, 0.4, 0.34), 0.0);
                } else {
                    b.mat(L_PAINT, M_DEFAULT, rgb(0.5, 0.51, 0.52), 0.45);
                }
                b.uv_scale = 0.6;
                b.cyl(c - d * 0.03, c + d * 0.03, R + 0.012, R + 0.012, 10, false, false);
                next += 1.0;
            }
        }
    }
    // sleepers under the low runs, a steel trestle under each end of the arch
    let mut a = 1.2;
    while a < total {
        let p = at(a);
        let q = at((a + 0.4).min(total));
        let dir = (q - p).normalize_or(Vec2::X);
        let yaw = (-dir.y).atan2(dir.x);
        let g = gh(p);
        if a < plan.arch.0 - 0.6 || a > plan.arch.1 + 0.6 {
            b.mat(L_CONCRETE, M_DEFAULT, rgb(0.74, 0.73, 0.7), 0.0);
            b.uv_scale = 0.6;
            b.with(Mat4::from_translation(Vec3::new(p.x, g, p.y)) * Mat4::from_rotation_y(yaw), |b| {
                slab(b, Vec3::new(0.0, LOW - R - 0.02, 0.0), 0.17, 0.68, 0.9, 0.02);
                // a strap of flat iron over each pipe
                b.mat(L_RUST, M_METAL, rgb(0.34, 0.27, 0.23), 0.0);
                for z in [-0.27f32, 0.27] {
                    let hoop: Vec<Vec3> = (0..=8).map(|k| {
                        let an = k as f32 / 8.0 * std::f32::consts::PI;
                        Vec3::new(0.0, LOW + an.sin() * (R + 0.016), z + an.cos() * (R + 0.016))
                    }).collect();
                    b.tube(&hoop, &|_| 0.012, 3, false);
                }
            });
        }
        a += 3.9;
    }
    for a in [plan.arch.0 + 0.55, plan.arch.1 - 0.55] {
        let p = at(a);
        let g = gh(p);
        b.mat(L_RUST, M_DEFAULT, rgb(0.42, 0.36, 0.32), 0.0);
        b.uv_scale = 0.5;
        for z in [-0.62f32, 0.62] {
            b.boxx(Vec3::new(p.x, g + (HIGH - R) * 0.5 - 0.1, p.y + z), Vec3::new(0.06, (HIGH - R) * 0.5 + 0.1, 0.06));
        }
        b.boxx(Vec3::new(p.x, g + HIGH - R - 0.05, p.y), Vec3::new(0.07, 0.05, 0.72));
        if lod == 0 {
            // cross braces
            for k in 0..3 {
                let (y0, y1) = (g + 0.3 + k as f32 * 1.45, g + 0.3 + (k + 1) as f32 * 1.45);
                let (z0, z1) = if k % 2 == 0 { (-0.62, 0.62) } else { (0.62, -0.62) };
                b.tube(&[Vec3::new(p.x, y0, p.y + z0), Vec3::new(p.x, y1, p.y + z1)], &|_| 0.022, 4, false);
            }
        }
    }
    // the chamber the pipes go down into: a concrete box with a rusted iron lid
    {
        let c = key[key.len() - 1];
        let g = gh(Vec2::new(c.x, c.z));
        b.mat(L_CRACKED, M_DEFAULT, rgb(0.72, 0.71, 0.68), 0.0);
        b.uv_scale = 0.5;
        slab(&mut b, Vec3::new(c.x - 0.25, g + 0.32, c.z), 0.95, 0.85, 0.8, 0.03);
        b.mat(L_RUSTPAINT, M_DEFAULT, rgb(0.6, 0.55, 0.5), 0.0);
        b.with(Mat4::from_translation(Vec3::new(c.x - 0.75, g + 0.33, c.z + 0.2)) * Mat4::from_rotation_y(0.2), |b| slab(b, Vec3::new(0.0, 0.012, 0.0), 0.36, 0.36, 0.012, 0.004));
    }
    desc(b)
}

/// A wire hanging between two points.
fn hang(b: &mut MeshBuilder, a: Vec3, c: Vec3, sag: f32, r: f32) {
    let pts: Vec<Vec3> = (0..=12).map(|i| {
        let t = i as f32 / 12.0;
        a.lerp(c, t) - Vec3::Y * (sag * 4.0 * t * (1.0 - t))
    }).collect();
    b.tube(&pts, &|_| r, 4, false);
}

/// Service wires: from the nearest pole of the line to a bracket on every building that has one.
fn wires(world: &World, pole_top: f32) -> Option<ModelDesc> {
    let mut b = MeshBuilder::new();
    b.detail = 1;
    b.mat(L_WHITE, M_DEFAULT, rgb(0.02, 0.02, 0.022), 0.55);
    let poles: Vec<&PropInst> = world.props.iter().filter(|p| p.kind == PropKind::Pole && sd(p.pos.x, p.pos.z) < 30.0).collect();
    let mut any = false;
    for bl in &world.town.blds {
        let Some(br) = bl.bracket else { continue };
        let (s, co) = bl.yaw.sin_cos();
        let at = Vec3::new(bl.c.x + br.x * co + br.z * s, world.base_h(bl.c.x, bl.c.y) + br.y, bl.c.y - br.x * s + br.z * co);
        if let Some(p) = poles.iter().min_by(|a, c| (a.pos - at).length().total_cmp(&(c.pos - at).length())) {
            let d = (p.pos - at).length();
            if d < 42.0 {
                for k in 0..2 {
                    hang(&mut b, p.pos + Vec3::Y * (pole_top - 0.75 - 0.12 * k as f32), at + Vec3::Y * (0.1 * k as f32), d * 0.035 + 0.1 * k as f32, 0.008);
                }
                any = true;
            }
        }
    }
    if any { Some(desc(b)) } else { None }
}

/// Everything of the town that is one mesh in the world rather than a model set down in it.
pub fn world_meshes(world: &World, pole_top: f32) -> Vec<WorldMesh> {
    let mut out = Vec::new();
    for (si, st) in world.town.streets.iter().enumerate() {
        let len = st.path.length();
        let n = ((len - st.s0) / 16.0).ceil().max(1.0) as usize;
        for k in 0..n {
            let (a, e) = (st.s0 + (len - st.s0) * k as f32 / n as f32, st.s0 + (len - st.s0) * (k + 1) as f32 / n as f32);
            out.push(WorldMesh { lods: vec![asphalt(world, si, a, e, 0.55, 0.55), asphalt(world, si, a, e, 1.7, 1.3)], lod_dist: [42.0, 1e9], max_dist: 1e9, shadow_dist: 0.0 });
        }
    }
    for run in world.town.decks.chunks(4) {
        out.push(WorldMesh { lods: vec![paving(run, 0), paving(run, 1)], lod_dist: [55.0, 1e9], max_dist: 1e9, shadow_dist: 0.0 });
    }
    out.push(WorldMesh { lods: vec![pipes(world, 0), pipes(world, 1)], lod_dist: [70.0, 1e9], max_dist: 1e9, shadow_dist: 1e9 });
    if let Some(w) = wires(world, pole_top) {
        out.push(WorldMesh { lods: vec![w], lod_dist: [1e9, 1e9], max_dist: 600.0, shadow_dist: 0.0 });
    }
    out
}

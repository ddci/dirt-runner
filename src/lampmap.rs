//! The light of the street lamps on the ground, baked into a map of the world.
//!
//! Lamps do not move, and neither do the houses that stand in their light, so what each lamp does to the ground
//! can be worked out once. The map has a texel for every texel of the height map: the light falling on level
//! ground there (RGB, as the square root of a fraction of `E_MAX`) and how much of it the buildings let through
//! (A). The shaders use the first far from the camera, in place of working the lamps out one by one, and the
//! second near it, as the lamps' shadows. A lamp that is knocked down has its patch of the map baked again.
use crate::render::{LampSet, PL_GRID};
use crate::world::{BoxCollider, HALF, HM, WORLD};
use glam::{Vec2, Vec3};

/// The brightest the map can hold (the shader knows this number too).
pub const E_MAX: f32 = 8.0;
/// A lamp's strength before dusk, flicker and the rest are applied.
pub const POWER: f32 = 10.0;

/// Does the stretch from `a` to `b` pass through the box? (A box that `a` itself stands in does not count:
/// the ground under a house is not asked about.)
fn blocked(a: Vec3, b: Vec3, bx: &BoxCollider) -> bool {
    let (s, co) = bx.yaw.sin_cos();
    let loc = |p: Vec3| {
        let d = p - bx.center;
        Vec3::new(d.x * co - d.z * s, d.y, d.x * s + d.z * co)
    };
    let (a, b) = (loc(a), loc(b));
    if a.x.abs() < bx.half.x && a.z.abs() < bx.half.z {
        return false;
    }
    let d = b - a;
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    for k in 0..3 {
        if d[k].abs() < 1e-6 {
            if a[k].abs() > bx.half[k] {
                return false;
            }
        } else {
            let (u, v) = ((-bx.half[k] - a[k]) / d[k], (bx.half[k] - a[k]) / d[k]);
            t0 = t0.max(u.min(v));
            t1 = t1.min(u.max(v));
            if t0 > t1 {
                return false;
            }
        }
    }
    true
}

/// Bake the texels `x0..x1` by `y0..y1` of the map. Returns them as RGBA8, row by row.
pub fn bake(set: &LampSet, alive: &[bool], height: &[f32], boxes: &[BoxCollider], rect: [usize; 4]) -> Vec<u8> {
    let [x0, y0, x1, y1] = rect;
    // one texel more all round, for the softening at the end
    let (ex0, ey0, ex1, ey1) = (x0.saturating_sub(1), y0.saturating_sub(1), (x1 + 1).min(HM), (y1 + 1).min(HM));
    let (w, h) = (ex1 - ex0, ey1 - ey0);
    // what could stand in each lamp's light
    let near: Vec<Vec<&BoxCollider>> = (0..set.n)
        .map(|i| {
            let (p, reach) = (Vec2::new(set.pos[i][0], set.pos[i][2]), set.pos[i][3]);
            boxes.iter().filter(|b| b.half.x > 0.0 && b.half.y > 0.2 && (Vec2::new(b.center.x, b.center.z) - p).length() < reach + Vec2::new(b.half.x, b.half.z).length()).collect()
        })
        .collect();
    let texel = WORLD / HM as f32;
    let cells = PL_GRID as f32 / WORLD;
    let mut acc = vec![[0.0f32; 4]; w * h];
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).min(8);
    let rows = h.div_ceil(threads).max(1);
    std::thread::scope(|sc| {
        for (band, chunk) in acc.chunks_mut(rows * w).enumerate() {
            let near = &near;
            sc.spawn(move || {
                for (k, out) in chunk.iter_mut().enumerate() {
                    let (tx, ty) = (ex0 + k % w, ey0 + band * rows + k / w);
                    let (x, z) = ((tx as f32 + 0.5) * texel - HALF, (ty as f32 + 0.5) * texel - HALF);
                    let (cx, cz) = ((((x + HALF) * cells) as usize).min(PL_GRID - 1), (((z + HALF) * cells) as usize).min(PL_GRID - 1));
                    let ci = cz * PL_GRID + cx;
                    let words = [set.grid[ci / 2][(ci % 2) * 2], set.grid[ci / 2][(ci % 2) * 2 + 1]];
                    if words[0] & 255 == 255 {
                        *out = [0.0, 0.0, 0.0, 1.0];
                        continue;
                    }
                    let p = Vec3::new(x, height[ty * HM + tx] + 0.1, z);
                    let (mut e, mut open, mut all) = (Vec3::ZERO, 0.0f32, 0.0f32);
                    for j in 0..8 {
                        let id = ((words[j / 4] >> ((j % 4) * 8)) & 255) as usize;
                        if id == 255 {
                            break;
                        }
                        if !alive[id] {
                            continue;
                        }
                        let l = Vec3::new(set.pos[id][0], set.pos[id][1], set.pos[id][2]);
                        let d = l - p;
                        let (d2, rr) = (d.length_squared(), set.pos[id][3] * set.pos[id][3]);
                        if d2 > rr {
                            continue;
                        }
                        let fall = 1.0 - d2 / rr;
                        let power = POWER * fall * fall / (1.0 + d2 * 0.045) * (d.y / d2.sqrt()).max(0.0);
                        all += power;
                        if !near[id].iter().any(|b| blocked(p, l, b)) {
                            open += power;
                            e += Vec3::new(set.col[id][0], set.col[id][1], set.col[id][2]) * power;
                        }
                    }
                    *out = [e.x, e.y, e.z, if all > 1e-5 { open / all } else { 1.0 }];
                }
            });
        }
    });
    // the edge of a shadow is not drawn with a ruler: soften it by a texel
    let at = |x: isize, y: isize| acc[y.clamp(0, h as isize - 1) as usize * w + x.clamp(0, w as isize - 1) as usize];
    let mut out = Vec::with_capacity((x1 - x0) * (y1 - y0) * 4);
    for ty in y0..y1 {
        for tx in x0..x1 {
            let (lx, ly) = ((tx - ex0) as isize, (ty - ey0) as isize);
            let mut s = [0.0f32; 4];
            for (dy, wy) in [(-1isize, 1.0f32), (0, 2.0), (1, 1.0)] {
                for (dx, wx) in [(-1isize, 1.0f32), (0, 2.0), (1, 1.0)] {
                    let v = at(lx + dx, ly + dy);
                    for c in 0..4 {
                        s[c] += v[c] * wx * wy / 16.0;
                    }
                }
            }
            for c in 0..3 {
                out.push(((s[c] / E_MAX).clamp(0.0, 1.0).sqrt() * 255.0 + 0.5) as u8);
            }
            out.push((s[3].clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        }
    }
    out
}

/// The texels a lamp at `p` with the given reach can light: `x0, y0, x1, y1` (the last two exclusive).
pub fn rect_of(p: Vec3, reach: f32) -> [usize; 4] {
    let t = |v: f32| (((v + HALF) / WORLD * HM as f32).floor().max(0.0) as usize).min(HM);
    [t(p.x - reach - 1.0), t(p.z - reach - 1.0), (t(p.x + reach + 1.0) + 1).min(HM), (t(p.z + reach + 1.0) + 1).min(HM)]
}

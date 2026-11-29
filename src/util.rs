//! Small math / noise / RNG helpers shared by the whole engine.
#![allow(dead_code)]
use glam::{Vec2, Vec3};

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}
#[inline]
pub fn saturate(x: f32) -> f32 {
    x.clamp(0.0, 1.0)
}
#[inline]
pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = saturate((x - e0) / (e1 - e0));
    t * t * (3.0 - 2.0 * t)
}
#[inline]
pub fn remap(x: f32, a: f32, b: f32, c: f32, d: f32) -> f32 {
    c + (d - c) * saturate((x - a) / (b - a))
}
/// Exponential smoothing factor that is frame-rate independent.
#[inline]
pub fn damp(rate: f32, dt: f32) -> f32 {
    1.0 - (-rate * dt).exp()
}

// ---------------------------------------------------------------- RNG
#[derive(Clone)]
pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03);
        r.next_u32();
        r
    }
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        // PCG-ish xorshift*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545F4914F6CDD1D) >> 32) as u32
    }
    /// Uniform in [0,1)
    #[inline]
    pub fn f(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16777216.0
    }
    #[inline]
    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }
    /// Uniform in [-1,1)
    #[inline]
    pub fn sf(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
    pub fn int(&mut self, n: u32) -> u32 {
        self.next_u32() % n.max(1)
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn unit_vec(&mut self) -> Vec3 {
        loop {
            let v = Vec3::new(self.sf(), self.sf(), self.sf());
            let l = v.length_squared();
            if l > 0.01 && l <= 1.0 {
                return v / l.sqrt();
            }
        }
    }
}

// ---------------------------------------------------------------- hashing
#[inline]
pub fn hash2i(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x85EBCA6B) ^ (y as u32).wrapping_mul(0xC2B2AE35) ^ seed.wrapping_mul(0x27D4EB2F);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A2D39);
    h ^= h >> 15;
    h
}
#[inline]
pub fn hash3i(x: i32, y: i32, z: i32, seed: u32) -> u32 {
    hash2i(x ^ (z.wrapping_mul(0x632BE5AB_u32 as i32)), y.wrapping_add(z.wrapping_mul(7919)), seed)
}
#[inline]
pub fn h01(h: u32) -> f32 {
    (h >> 8) as f32 / 16777216.0
}

#[inline]
fn fade(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn grad2(h: u32, x: f32, y: f32) -> f32 {
    // 8 gradient directions
    let a = (h & 0xFFFF) as f32 * (std::f32::consts::TAU / 65536.0);
    a.cos() * x + a.sin() * y
}

/// 2D gradient noise in roughly [-1,1]. `period` > 0 makes it tile with that lattice period.
pub fn gnoise2(x: f32, y: f32, seed: u32, period: i32) -> f32 {
    let xf = x.floor();
    let yf = y.floor();
    let (mut x0, mut y0) = (xf as i32, yf as i32);
    let (mut x1, mut y1) = (x0 + 1, y0 + 1);
    if period > 0 {
        x0 = x0.rem_euclid(period);
        y0 = y0.rem_euclid(period);
        x1 = x1.rem_euclid(period);
        y1 = y1.rem_euclid(period);
    }
    let fx = x - xf;
    let fy = y - yf;
    let u = fade(fx);
    let v = fade(fy);
    let n00 = grad2(hash2i(x0, y0, seed), fx, fy);
    let n10 = grad2(hash2i(x1, y0, seed), fx - 1.0, fy);
    let n01 = grad2(hash2i(x0, y1, seed), fx, fy - 1.0);
    let n11 = grad2(hash2i(x1, y1, seed), fx - 1.0, fy - 1.0);
    lerp(lerp(n00, n10, u), lerp(n01, n11, u), v) * 1.41
}

/// Fractal noise, output roughly [-1,1].
pub fn fbm2(x: f32, y: f32, octaves: u32, seed: u32, period: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    let mut p = period;
    let mut norm = 0.0;
    for o in 0..octaves {
        sum += amp * gnoise2(x * f, y * f, seed.wrapping_add(o * 131), p);
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
        p *= 2;
    }
    sum / norm
}

/// Ridged fractal noise in [0,1].
pub fn ridged2(x: f32, y: f32, octaves: u32, seed: u32, period: i32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    let mut p = period;
    let mut norm = 0.0;
    for o in 0..octaves {
        let n = 1.0 - gnoise2(x * f, y * f, seed.wrapping_add(o * 977), p).abs();
        sum += amp * n * n;
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
        p *= 2;
    }
    sum / norm
}

/// Cellular (Worley) noise: returns (F1, F2, cell hash 0..1). Tileable with `period` > 0.
pub fn worley2(x: f32, y: f32, seed: u32, period: i32) -> (f32, f32, f32) {
    let xi = x.floor() as i32;
    let yi = y.floor() as i32;
    let mut f1 = 9.0f32;
    let mut f2 = 9.0f32;
    let mut id = 0.0;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = xi + dx;
            let cy = yi + dy;
            let (wx, wy) = if period > 0 { (cx.rem_euclid(period), cy.rem_euclid(period)) } else { (cx, cy) };
            let h = hash2i(wx, wy, seed);
            let px = cx as f32 + h01(h);
            let py = cy as f32 + h01(h.wrapping_mul(0x9E3779B1).rotate_left(13));
            let d = ((px - x) * (px - x) + (py - y) * (py - y)).sqrt();
            if d < f1 {
                f2 = f1;
                f1 = d;
                id = h01(h.rotate_left(7).wrapping_mul(0x85EBCA6B));
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    (f1, f2, id)
}

pub fn gnoise3(p: Vec3, seed: u32) -> f32 {
    let pf = p.floor();
    let (x0, y0, z0) = (pf.x as i32, pf.y as i32, pf.z as i32);
    let f = p - pf;
    let u = Vec3::new(fade(f.x), fade(f.y), fade(f.z));
    let g = |ix: i32, iy: i32, iz: i32| -> f32 {
        let h = hash3i(x0 + ix, y0 + iy, z0 + iz, seed);
        let gx = h01(h) * 2.0 - 1.0;
        let gy = h01(h.wrapping_mul(0x9E3779B1)) * 2.0 - 1.0;
        let gz = h01(h.wrapping_mul(0x85EBCA6B).rotate_left(11)) * 2.0 - 1.0;
        gx * (f.x - ix as f32) + gy * (f.y - iy as f32) + gz * (f.z - iz as f32)
    };
    let x00 = lerp(g(0, 0, 0), g(1, 0, 0), u.x);
    let x10 = lerp(g(0, 1, 0), g(1, 1, 0), u.x);
    let x01 = lerp(g(0, 0, 1), g(1, 0, 1), u.x);
    let x11 = lerp(g(0, 1, 1), g(1, 1, 1), u.x);
    lerp(lerp(x00, x10, u.y), lerp(x01, x11, u.y), u.z) * 1.2
}

pub fn fbm3(p: Vec3, octaves: u32, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut f = 1.0;
    let mut norm = 0.0;
    for o in 0..octaves {
        sum += amp * gnoise3(p * f, seed.wrapping_add(o * 71));
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
    }
    sum / norm
}

// ---------------------------------------------------------------- splines
/// Catmull-Rom position on a polyline (optionally closed). `t` in segment units.
pub fn catmull(points: &[Vec2], t: f32, closed: bool) -> Vec2 {
    let n = points.len() as i32;
    let i = t.floor() as i32;
    let f = t - i as f32;
    let idx = |k: i32| -> Vec2 {
        if closed {
            points[k.rem_euclid(n) as usize]
        } else {
            points[k.clamp(0, n - 1) as usize]
        }
    };
    let (p0, p1, p2, p3) = (idx(i - 1), idx(i), idx(i + 1), idx(i + 2));
    let f2 = f * f;
    let f3 = f2 * f;
    0.5 * ((2.0 * p1) + (-p0 + p2) * f + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * f2 + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * f3)
}

/// A densely sampled polyline with arc-length, used for roads and rivers.
#[derive(Clone, Default)]
pub struct Path {
    pub pts: Vec<Vec2>,
    pub dist: Vec<f32>,
    pub closed: bool,
}
impl Path {
    pub fn from_control(ctrl: &[Vec2], closed: bool, step: f32) -> Path {
        let segs = if closed { ctrl.len() } else { ctrl.len() - 1 };
        let mut pts = Vec::new();
        for s in 0..segs {
            let a = catmull(ctrl, s as f32, closed);
            let b = catmull(ctrl, s as f32 + 1.0, closed);
            let n = ((a - b).length() * 1.2 / step).ceil().max(1.0) as usize;
            for k in 0..n {
                pts.push(catmull(ctrl, s as f32 + k as f32 / n as f32, closed));
            }
        }
        if !closed {
            pts.push(catmull(ctrl, segs as f32, false));
        }
        let mut dist = vec![0.0; pts.len()];
        for i in 1..pts.len() {
            dist[i] = dist[i - 1] + (pts[i] - pts[i - 1]).length();
        }
        Path { pts, dist, closed }
    }
    pub fn length(&self) -> f32 {
        let l = *self.dist.last().unwrap();
        if self.closed {
            l + (self.pts[0] - *self.pts.last().unwrap()).length()
        } else {
            l
        }
    }
    /// Position and unit tangent at arc length `s`.
    pub fn at(&self, s: f32) -> (Vec2, Vec2) {
        let total = self.length();
        let s = if self.closed { s.rem_euclid(total) } else { s.clamp(0.0, total) };
        let i = match self.dist.binary_search_by(|d| d.partial_cmp(&s).unwrap()) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let n = self.pts.len();
        let j = if i + 1 < n { i + 1 } else if self.closed { 0 } else { i };
        if i == j {
            let t = (self.pts[i] - self.pts[i.saturating_sub(1)]).normalize_or_zero();
            return (self.pts[i], t);
        }
        let seg = self.pts[j] - self.pts[i];
        let l = seg.length().max(1e-6);
        let f = ((s - self.dist[i]) / l).clamp(0.0, 1.0);
        (self.pts[i] + seg * f, seg / l)
    }
}

/// Distance from point to segment, with the parametric position along it.
#[inline]
pub fn seg_dist(p: Vec2, a: Vec2, b: Vec2) -> (f32, f32) {
    let ab = b - a;
    let t = ((p - a).dot(ab) / ab.length_squared().max(1e-9)).clamp(0.0, 1.0);
    ((a + ab * t - p).length(), t)
}

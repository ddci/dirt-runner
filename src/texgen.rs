//! Procedural material textures: every surface in the game is generated here at start-up.
use crate::util::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

pub const L_WHITE: u8 = 0;
pub const L_GRASS: u8 = 1;
pub const L_FOREST: u8 = 2;
pub const L_DIRT: u8 = 3;
pub const L_MUD: u8 = 4;
pub const L_ROCK: u8 = 5;
pub const L_BARK_SPRUCE: u8 = 6;
pub const L_BARK_PINE: u8 = 7;
pub const L_BARK_BIRCH: u8 = 8;
pub const L_SPRUCE: u8 = 9;
pub const L_PINE: u8 = 10;
pub const L_BIRCH: u8 = 11;
pub const L_BUSH: u8 = 12;
pub const L_GRASS_CARD: u8 = 13;
pub const L_PLANKS: u8 = 14;
pub const L_LOGS: u8 = 15;
pub const L_LOG_END: u8 = 16;
pub const L_ROOF: u8 = 17;
pub const L_BRICK: u8 = 18;
pub const L_PAINTED: u8 = 19;
pub const L_RUST: u8 = 20;
pub const L_RUBBER: u8 = 21;
pub const L_CANVAS: u8 = 22;
pub const L_HAY: u8 = 23;
pub const L_WATER_N: u8 = 24;
pub const L_PAINT: u8 = 25;
pub const L_SPRUCE_FAR: u8 = 26;
pub const L_CONCRETE: u8 = 27;
pub const L_LARCH: u8 = 28;
pub const L_ROWAN: u8 = 29;
pub const L_DRYMUD: u8 = 30;
pub const L_LEAVES: u8 = 31;
pub const L_MOSS: u8 = 32;
pub const L_GRASS_CARD2: u8 = 33;
pub const L_GRASS_CARD3: u8 = 34;
pub const L_STONE: u8 = 35;
pub const L_DRYWALL: u8 = 36;
pub const L_TREAD: u8 = 37;
pub const L_LEATHER: u8 = 38;
pub const L_RADIATOR: u8 = 39;
/// whole sprays for the far tree models, where a sprig would be a speck
pub const L_BIRCH_FAR: u8 = 40;
pub const L_PINE_FAR: u8 = 41;
// the town: photographed street and wall surfaces, used as they are
pub const L_ASPHALT: u8 = 42;
pub const L_ASPHALT2: u8 = 43;
pub const L_PAVING: u8 = 44;
pub const L_CRACKED: u8 = 45;
pub const L_BRICK_RED: u8 = 46;
pub const L_BRICK_PATCH: u8 = 47;
pub const L_PLASTER: u8 = 48;
pub const L_PLASTER_BRICK: u8 = 49;
pub const L_PANEL: u8 = 50;
pub const L_SLATE: u8 = 51;
pub const L_RUSTPAINT: u8 = 52;
pub const L_DEBRIS: u8 = 53;
/// lettering: tyre markings, number plates, stencils, data plates (see `decals`)
pub const L_DECALS: u8 = 54;
/// more ground plants, 4 x 4 to a sheet (tools/make_ground_cover.py): meadow and verge; water's edge, wood and waste ground
pub const L_GROUND_A: u8 = 55;
pub const L_GROUND_B: u8 = 56;
pub const L_BUILTIN: usize = 57;
pub const L_COUNT: usize = L_BUILTIN + crate::scan_gen::MATS.len();

pub struct Materials {
    pub res: usize,
    pub layers: usize,
    /// [layer][mip] RGBA8 (sRGB colour + alpha/height)
    pub albedo: Vec<Vec<Vec<u8>>>,
    /// [layer][mip] RGBA8 (normal.xy, roughness, ao)
    pub normal: Vec<Vec<Vec<u8>>>,
}

struct Tex {
    n: usize,
    c: Vec<[f32; 3]>,
    a: Vec<f32>,
    h: Vec<f32>,
    r: Vec<f32>,
    /// normal map strength
    bump: f32,
    cutout: bool,
    ao_strength: f32,
}

impl Tex {
    fn new(n: usize) -> Tex {
        Tex { n, c: vec![[1.0; 3]; n * n], a: vec![1.0; n * n], h: vec![0.5; n * n], r: vec![0.6; n * n], bump: 1.0, cutout: false, ao_strength: 1.0 }
    }
    fn clear_cutout(n: usize, bg: [f32; 3]) -> Tex {
        let mut t = Tex::new(n);
        t.c = vec![bg; n * n];
        t.a = vec![0.0; n * n];
        t.h = vec![0.0; n * n];
        t.cutout = true;
        t
    }
    /// Fill every texel from a function of (u, v) in [0,1): returns (rgb, height, roughness).
    fn fill(&mut self, f: impl Fn(f32, f32) -> ([f32; 3], f32, f32)) {
        let n = self.n;
        for y in 0..n {
            for x in 0..n {
                let (c, h, r) = f((x as f32 + 0.5) / n as f32, (y as f32 + 0.5) / n as f32);
                let i = y * n + x;
                self.c[i] = c;
                self.h[i] = h;
                self.r[i] = r;
            }
        }
    }
    /// Tapered capsule stroke in pixel units (of a 1024 reference; scaled to the real size). Wraps around.
    #[allow(clippy::too_many_arguments)]
    fn seg(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, w0: f32, w1: f32, col: [f32; 3], hgt: f32, rough: f32) {
        let s = self.n as f32 / 1024.0;
        let (x0, y0, x1, y1, w0, w1) = (x0 * s, y0 * s, x1 * s, y1 * s, (w0 * s).max(0.35), (w1 * s).max(0.35));
        let wm = w0.max(w1) + 1.5;
        let (bx0, bx1) = ((x0.min(x1) - wm).floor() as i32, (x0.max(x1) + wm).ceil() as i32);
        let (by0, by1) = ((y0.min(y1) - wm).floor() as i32, (y0.max(y1) + wm).ceil() as i32);
        let (dx, dy) = (x1 - x0, y1 - y0);
        let l2 = (dx * dx + dy * dy).max(1e-6);
        let n = self.n as i32;
        for py in by0..=by1 {
            if self.cutout && (py < 0 || py >= n) {
                continue;
            }
            for px in bx0..=bx1 {
                if self.cutout && (px < 0 || px >= n) {
                    continue;
                }
                let (fx, fy) = (px as f32 + 0.5, py as f32 + 0.5);
                let t = (((fx - x0) * dx + (fy - y0) * dy) / l2).clamp(0.0, 1.0);
                let d = ((fx - x0 - dx * t).powi(2) + (fy - y0 - dy * t).powi(2)).sqrt();
                let w = lerp(w0, w1, t) * 0.5;
                let cov = saturate(w - d + 0.5);
                if cov <= 0.0 {
                    continue;
                }
                let i = (py.rem_euclid(n) * n + px.rem_euclid(n)) as usize;
                let prof = (1.0 - (d / w.max(0.5)).min(1.0).powi(2)).sqrt();
                let k = if self.cutout { cov.max(0.0) } else { cov };
                // within cutouts colour bleeds fully to avoid dark fringes
                let kc = if self.cutout && self.a[i] < 0.5 { 1.0 } else { k };
                for ch in 0..3 {
                    self.c[i][ch] = lerp(self.c[i][ch], col[ch] * (0.72 + 0.28 * prof), kc);
                }
                self.a[i] = self.a[i].max(cov);
                self.h[i] = self.h[i].max(hgt * (0.4 + 0.6 * prof) * cov);
                self.r[i] = lerp(self.r[i], rough, k);
            }
        }
    }
    /// Leaf-shaped blob (pointed ellipse) centred at (x, y), long axis along angle.
    #[allow(clippy::too_many_arguments)]
    fn leaf(&mut self, x: f32, y: f32, len: f32, wid: f32, ang: f32, col: [f32; 3], hgt: f32, rough: f32) {
        let s = self.n as f32 / 1024.0;
        let (x, y, len, wid) = (x * s, y * s, len * s, wid * s);
        let (sn, cs) = ang.sin_cos();
        let r = len * 0.5 + 1.5;
        let n = self.n as i32;
        for py in (y - r).floor() as i32..=(y + r).ceil() as i32 {
            if self.cutout && (py < 0 || py >= n) {
                continue;
            }
            for px in (x - r).floor() as i32..=(x + r).ceil() as i32 {
                if self.cutout && (px < 0 || px >= n) {
                    continue;
                }
                let (dx, dy) = (px as f32 + 0.5 - x, py as f32 + 0.5 - y);
                let u = (dx * cs + dy * sn) / (len * 0.5); // -1..1 along
                let v = (-dx * sn + dy * cs) / (wid * 0.5);
                if u.abs() > 1.0 {
                    continue;
                }
                // width profile: rounded base, pointed tip
                let wprof = (1.0 - u * u).sqrt() * (1.0 - 0.35 * u.max(0.0));
                let d = (wprof - v.abs()) * wid * 0.5;
                let cov = saturate(d + 0.5);
                if cov <= 0.0 {
                    continue;
                }
                let i = (py.rem_euclid(n) * n + px.rem_euclid(n)) as usize;
                let rib = 1.0 - 0.25 * (1.0 - (v.abs() * 3.0).min(1.0));
                let shade = (0.8 + 0.2 * (1.0 - v.abs())) * rib;
                let kc = if self.cutout && self.a[i] < 0.5 { 1.0 } else { cov };
                for ch in 0..3 {
                    self.c[i][ch] = lerp(self.c[i][ch], col[ch] * shade, kc);
                }
                self.a[i] = self.a[i].max(cov);
                self.h[i] = self.h[i].max(hgt * (1.0 - v.abs() * 0.5) * cov);
                self.r[i] = lerp(self.r[i], rough, cov);
            }
        }
    }

    fn finish(mut self) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
        let n = self.n;
        if self.cutout {
            // Bleed colours outward so that mip-mapping does not pull in the background colour.
            for _ in 0..6 {
                let src_c = self.c.clone();
                let src_a = self.a.clone();
                let mut filled = vec![false; n * n];
                for y in 0..n {
                    for x in 0..n {
                        let i = y * n + x;
                        if src_a[i] > 0.02 {
                            continue;
                        }
                        let mut acc = [0.0f32; 3];
                        let mut cnt = 0.0;
                        for (dx, dy) in [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)] {
                            let (xx, yy) = (x as i32 + dx, y as i32 + dy);
                            if xx < 0 || yy < 0 || xx >= n as i32 || yy >= n as i32 {
                                continue;
                            }
                            let j = yy as usize * n + xx as usize;
                            if src_a[j] > 0.02 || filled[j] {
                                for ch in 0..3 {
                                    acc[ch] += src_c[j][ch];
                                }
                                cnt += 1.0;
                            }
                        }
                        if cnt > 0.0 {
                            self.c[i] = [acc[0] / cnt, acc[1] / cnt, acc[2] / cnt];
                            filled[i] = true;
                        }
                    }
                }
                for i in 0..n * n {
                    if filled[i] {
                        self.a[i] = 0.021;
                    }
                }
            }
            for i in 0..n * n {
                if self.a[i] <= 0.022 {
                    self.a[i] = 0.0;
                }
            }
        }
        // normals + ao from height
        let mut albedo = vec![0u8; n * n * 4];
        let mut normal = vec![0u8; n * n * 4];
        let wrap = |v: i32| -> usize {
            if self.cutout {
                v.clamp(0, n as i32 - 1) as usize
            } else {
                v.rem_euclid(n as i32) as usize
            }
        };
        let hs = self.bump * n as f32 / 256.0;
        for y in 0..n {
            for x in 0..n {
                let i = y * n + x;
                let hx = self.h[y * n + wrap(x as i32 + 1)] - self.h[y * n + wrap(x as i32 - 1)];
                let hy = self.h[wrap(y as i32 + 1) * n + x] - self.h[wrap(y as i32 - 1) * n + x];
                let nx = -hx * hs;
                let ny = -hy * hs;
                let inv = 1.0 / (nx * nx + ny * ny + 1.0).sqrt();
                // cheap cavity AO: compare with a wider neighbourhood
                let mut avg = 0.0;
                for (dx, dy) in [(-3i32, 0i32), (3, 0), (0, -3), (0, 3), (-2, -2), (2, 2), (-2, 2), (2, -2)] {
                    avg += self.h[wrap(y as i32 + dy) * n + wrap(x as i32 + dx)];
                }
                let ao = saturate(1.0 - (avg / 8.0 - self.h[i]).max(0.0) * 2.5 * self.ao_strength);
                let c = self.c[i];
                // colours are authored as linear reflectance; the texture is stored sRGB-encoded
                let enc = |x: f32| -> u8 {
                    let x = saturate(x);
                    let v = if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
                    (v * 255.0 + 0.5) as u8
                };
                albedo[i * 4] = enc(c[0]);
                albedo[i * 4 + 1] = enc(c[1]);
                albedo[i * 4 + 2] = enc(c[2]);
                albedo[i * 4 + 3] = (saturate(if self.cutout { self.a[i] } else { self.h[i] }) * 255.0 + 0.5) as u8;
                normal[i * 4] = ((nx * inv * 0.5 + 0.5) * 255.0 + 0.5) as u8;
                normal[i * 4 + 1] = ((ny * inv * 0.5 + 0.5) * 255.0 + 0.5) as u8;
                normal[i * 4 + 2] = (saturate(self.r[i]) * 255.0 + 0.5) as u8;
                normal[i * 4 + 3] = (ao * 255.0 + 0.5) as u8;
            }
        }
        (mip_chain(albedo, n, self.cutout, true), mip_chain(normal, n, false, false))
    }
}

fn mip_chain(base: Vec<u8>, n: usize, cutout: bool, srgb: bool) -> Vec<Vec<u8>> {
    let mut out = vec![base];
    let mut s = n;
    let to_lin = |v: u8| -> f32 {
        let x = v as f32 / 255.0;
        if srgb { x * x } else { x }
    };
    let from_lin = |x: f32| -> u8 {
        let v = if srgb { x.max(0.0).sqrt() } else { x };
        (saturate(v) * 255.0 + 0.5) as u8
    };
    let mut level = 0;
    while s > 1 {
        let src = out.last().unwrap();
        let d = s / 2;
        let mut dst = vec![0u8; d * d * 4];
        for y in 0..d {
            for x in 0..d {
                let idx = [(2 * y) * s + 2 * x, (2 * y) * s + 2 * x + 1, (2 * y + 1) * s + 2 * x, (2 * y + 1) * s + 2 * x + 1];
                let mut acc = [0.0f32; 4];
                let mut wsum = 0.0;
                for i in idx {
                    let a = src[i * 4 + 3] as f32 / 255.0;
                    let w = if cutout { a + 0.004 } else { 1.0 };
                    for ch in 0..3 {
                        acc[ch] += to_lin(src[i * 4 + ch]) * w;
                    }
                    acc[3] += a;
                    wsum += w;
                }
                let o = (y * d + x) * 4;
                for ch in 0..3 {
                    dst[o + ch] = from_lin(acc[ch] / wsum);
                }
                let mut a = acc[3] / 4.0;
                if cutout {
                    // keep coverage from thinning out in the distance
                    a = saturate(a * (1.12 + 0.02 * level as f32));
                }
                dst[o + 3] = (a * 255.0 + 0.5) as u8;
            }
        }
        out.push(dst);
        s = d;
        level += 1;
    }
    out
}

fn mix3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [lerp(a[0], b[0], t), lerp(a[1], b[1], t), lerp(a[2], b[2], t)]
}
fn mul3(a: [f32; 3], k: f32) -> [f32; 3] {
    [a[0] * k, a[1] * k, a[2] * k]
}

// ------------------------------------------------------------------------------------------------
/// Where each piece of lettering lies in the decal layer: [u0, v0, u1, v1].
pub mod decal {
    pub const TYRE_V: f32 = 96.0 / 1024.0;
    pub const PLATE_TRUCK: [f32; 4] = [0.0, 0.125, 0.375, 0.25];
    pub const PLATE_VAN: [f32; 4] = [0.375, 0.125, 0.75, 0.25];
    pub const PLATE_TRAILER: [f32; 4] = [0.0, 0.625, 0.375, 0.75];
    pub const PLATE_CAR: [f32; 4] = [0.375, 0.625, 0.75, 0.75];
    pub const FLEET: [f32; 4] = [0.0, 0.25, 0.375, 0.375];
    pub const MAX_LOAD: [f32; 4] = [0.375, 0.25, 0.75, 0.375];
    pub const PRESSURE: [f32; 4] = [0.75, 0.25, 1.0, 0.375];
    pub const TAIL_NUMBER: [f32; 4] = [0.0, 0.375, 0.75, 0.5];
    pub const OWNER: [f32; 4] = [0.0, 0.5, 0.625, 0.5625];
    pub const DATA_PLATE: [f32; 4] = [0.75, 0.5, 1.0, 0.625];
    pub const SPEED_DISC: [f32; 4] = [0.75, 0.125, 0.875, 0.25];
    pub const BADGE_VAN: [f32; 4] = [0.75, 0.375, 1.0, 0.4375];
    pub const DOOR_LEGEND: [f32; 4] = [0.0, 0.5625, 0.75, 0.625];
    /// house numbers: eight plates in a row
    pub fn house(k: usize) -> [f32; 4] {
        let x = (k % 8) as f32 * 0.125;
        [x, 0.75, x + 0.125, 0.8125]
    }
    /// sheets for a notice board: eight in a row
    pub fn notice(k: usize) -> [f32; 4] {
        let x = (k % 8) as f32 * 0.125;
        [x, 0.8125, x + 0.125, 1.0]
    }
}

/// The lettering of the world, on one sheet. Everything is invented: makers, numbers, owners.
fn decals(t: &mut Tex) {
    let n = t.n as f32;
    // paint a rectangle (opaque): colour, height, roughness
    fn rect(t: &mut Tex, r: [f32; 4], c: [f32; 3], h: f32, rough: f32) {
        let n = t.n;
        for y in (r[1] * n as f32) as usize..((r[3] * n as f32) as usize).min(n) {
            for x in (r[0] * n as f32) as usize..((r[2] * n as f32) as usize).min(n) {
                let i = y * n + x;
                t.c[i] = c;
                t.a[i] = 1.0;
                t.h[i] = h;
                t.r[i] = rough;
            }
        }
    }
    // letter a line into a rectangle, as tall as it allows and centred; `weight` = half stroke width in font units
    fn text(t: &mut Tex, r: [f32; 4], s: &str, ink: [f32; 3], h: f32, weight: f32, stencil: bool) {
        let n = t.n;
        let (w, field) = crate::hud::text_field(s);
        let (px0, py0, px1, py1) = (r[0] * n as f32, r[1] * n as f32, r[2] * n as f32, r[3] * n as f32);
        // 6 units of capital plus a unit of air above and below
        let scale = ((py1 - py0) / 8.0).min((px1 - px0) / (w + 2.0));
        let ox = (px0 + px1) * 0.5 - w * scale * 0.5;
        let base = (py0 + py1) * 0.5 + 3.0 * scale;
        for y in py0 as usize..(py1 as usize).min(n) {
            for x in px0 as usize..(px1 as usize).min(n) {
                let (gx, gy) = ((x as f32 + 0.5 - ox) / scale, (base - (y as f32 + 0.5)) / scale);
                let mut d = field(gx, gy);
                if stencil {
                    // a stencil's bridges: thin gaps down through every letter
                    let bridge = ((gx * 0.9).fract() - 0.5).abs();
                    if bridge < 0.07 {
                        d = 9.0;
                    }
                }
                let aa = 0.7 / scale;
                let mut cov = 1.0 - smoothstep(weight - aa, weight + aa, d);
                let mut ink = ink;
                if t.a[y * n + x] < 0.5 && (stencil || weight > 0.5) {
                    // sprayed or brushed straight on to boards, years ago: the edge is ragged where the card
                    // lifted, the paint has flaked off in patches and gone thin and grey where it is left
                    let vn = |fx: f32, fy: f32, seed: u32| gnoise2(x as f32 * fx, y as f32 * fy, seed, 0) * 0.5 + 0.5;
                    let rag = vn(0.21, 0.21, 71) - 0.5;
                    let flake = vn(0.045, 0.06, 72) * 0.6 + vn(0.13, 0.2, 73) * 0.4;
                    cov = 1.0 - smoothstep(weight - aa, weight + aa, d + rag * 0.32 + smoothstep(0.585, 0.7, flake) * 2.0);
                    let thin = 0.6 + 0.4 * vn(0.03, 0.08, 74);
                    ink = [ink[0] * thin, ink[1] * thin, ink[2] * thin * 0.97];
                }
                if cov > 0.0 {
                    let i = y * n + x;
                    let k = cov;
                    t.c[i] = [lerp(t.c[i][0], ink[0], k), lerp(t.c[i][1], ink[1], k), lerp(t.c[i][2], ink[2], k)];
                    if t.a[i] < 0.5 {
                        t.c[i] = ink;
                    }
                    t.a[i] = t.a[i].max(cov);
                    t.h[i] = lerp(t.h[i], h, k);
                }
            }
        }
    }
    let inset = |r: [f32; 4], k: f32| -> [f32; 4] { [r[0] + k, r[1] + k, r[2] - k, r[3] - k] };
    let px = 1.0 / n.max(1.0) * (n / 1024.0);
    let _ = px;
    // ---- tyre sidewall: raised lettering, the same rubber as the rest
    rect(t, [0.0, 0.0, 1.0, decal::TYRE_V], [0.5; 3], 0.25, 0.85);
    text(t, [0.0, 4.0 / 1024.0, 1.0, 62.0 / 1024.0], "VOLOK    12.00R20    154/149J", [1.0; 3], 1.0, 0.42, false);
    text(t, [0.0, 64.0 / 1024.0, 1.0, 92.0 / 1024.0], "TUBE TYPE   M+S   MAX LOAD 3750 KG AT 650 KPA   MADE IN USSR   DOT 4T7 1289", [0.9; 3], 0.8, 0.4, false);
    // ---- number plates: white on black, a white edge
    for (r, s) in [(decal::PLATE_TRUCK, "47-19 KPA"), (decal::PLATE_VAN, "08-52 KPE"), (decal::PLATE_TRAILER, "31-07 KP"), (decal::PLATE_CAR, "E 46-12 HO")] {
        rect(t, r, [0.85, 0.85, 0.82], 0.7, 0.5);
        rect(t, inset(r, 6.0 / 1024.0), [0.02, 0.02, 0.022], 0.4, 0.45);
        text(t, inset(r, 12.0 / 1024.0), s, [0.88, 0.88, 0.84], 0.75, 0.5, false);
    }
    // ---- a speed disc: yellow, black figures
    {
        let r = decal::SPEED_DISC;
        let (cx, cy, rad) = ((r[0] + r[2]) * 0.5 * n, (r[1] + r[3]) * 0.5 * n, (r[2] - r[0]) * 0.5 * n - 2.0);
        for y in (r[1] * n) as usize..(r[3] * n) as usize {
            for x in (r[0] * n) as usize..(r[2] * n) as usize {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt();
                if d < rad {
                    let i = y * t.n + x;
                    t.c[i] = if d > rad * 0.88 { [0.03, 0.03, 0.03] } else { [0.85, 0.62, 0.05] };
                    t.a[i] = 1.0;
                    t.h[i] = 0.5;
                    t.r[i] = 0.5;
                }
            }
        }
        text(t, inset(r, 26.0 / 1024.0), "50", [0.03, 0.03, 0.03], 0.5, 0.55, false);
    }
    // ---- stencils sprayed on paint: white, with bridges
    let white = [0.86, 0.86, 0.82];
    text(t, decal::FLEET, "14-07", white, 0.5, 0.45, true);
    text(t, decal::MAX_LOAD, "MAX 5 T", white, 0.5, 0.45, true);
    text(t, decal::PRESSURE, "P 3.5", white, 0.5, 0.45, true);
    // the number again, by hand, large on the tailboard
    text(t, decal::TAIL_NUMBER, "47-19 KPA", white, 0.5, 0.55, false);
    text(t, decal::OWNER, "LESPROMHOZ No 2", white, 0.5, 0.45, true);
    // on the cab doors: whose it is and where it sleeps; on the van's nose the maker's name in cast letters
    text(t, decal::DOOR_LEGEND, "AVTOKOLONNA 3   GAR. No 14", white, 0.5, 0.45, true);
    text(t, decal::BADGE_VAN, "BURAN", [0.74, 0.75, 0.76], 0.9, 0.5, false);
    // ---- the maker's plate: stamped aluminium
    {
        let r = decal::DATA_PLATE;
        rect(t, r, [0.56, 0.56, 0.53], 0.5, 0.35);
        let rows = ["VOLOK MOTOR WORKS", "TYPE 6X6-255 B", "CHASSIS No 0041872", "GVW 19800 KG   1987"];
        let hh = (r[3] - r[1] - 0.012) / rows.len() as f32;
        for (k, s) in rows.iter().enumerate() {
            text(t, [r[0] + 0.008, r[1] + 0.006 + hh * k as f32, r[2] - 0.008, r[1] + 0.006 + hh * (k as f32 + 1.0)], s, [0.08, 0.08, 0.08], 0.2, 0.4, false);
        }
    }
    // ---- house numbers: white figures on blue enamel, the street below
    for (k, s) in ["2", "4", "6", "8", "11", "13", "15", "1A"].iter().enumerate() {
        let r = decal::house(k);
        rect(t, r, [0.9, 0.9, 0.88], 0.6, 0.3);
        rect(t, inset(r, 3.0 / 1024.0), [0.03, 0.12, 0.42], 0.5, 0.25);
        text(t, [r[0], r[1], r[2], r[1] + (r[3] - r[1]) * 0.68], s, [0.92, 0.92, 0.9], 0.6, 0.5, false);
        text(t, [r[0] + 0.004, r[1] + (r[3] - r[1]) * 0.66, r[2] - 0.004, r[3] - 0.003], "LESNAYA", [0.92, 0.92, 0.9], 0.6, 0.42, false);
    }
    // ---- notices: typed and handwritten sheets, sun-yellowed, with tear-off tabs
    let notes: [&[&str]; 8] = [
        &["FOR SALE", "PIGLETS", "ASK AT No 6"],
        &["WATER OFF", "MON 9-16", "ZHKH"],
        &["LOST DOG", "GREY, SHAGGY", "TEL 2-14-07"],
        &["FIREWOOD", "BIRCH, SPLIT", "TEL 2-31-55"],
        &["MEETING", "CLUB, FRI 18.00", "ALL TENANTS"],
        &["ROOM TO LET", "HOUSE 4 FLAT 9"],
        &["BUYING", "MUSHROOMS", "BERRIES"],
        &["DANCE", "SAT 20.00", "CLUB"],
    ];
    for (k, rows) in notes.iter().enumerate() {
        let r = decal::notice(k);
        let age = 0.82 + 0.12 * ((k * 5 % 4) as f32 / 3.0);
        rect(t, inset(r, 2.0 / 1024.0), [0.9 * age, 0.88 * age, 0.76 * age], 0.5, 0.8);
        let body = [r[0] + 0.006, r[1] + 0.008, r[2] - 0.006, r[1] + (r[3] - r[1]) * 0.72];
        let hh = (body[3] - body[1]) / 3.0;
        for (j, s) in rows.iter().enumerate() {
            text(t, [body[0], body[1] + hh * j as f32, body[2], body[1] + hh * (j as f32 + 1.0)], s, if j == 0 { [0.5, 0.06, 0.05] } else { [0.08, 0.08, 0.14] }, 0.5, if j == 0 { 0.5 } else { 0.38 }, false);
        }
        // tear-off tabs along the bottom: cut lines, one or two already gone
        for tab in 0..6 {
            let x0 = r[0] + 0.004 + tab as f32 * (r[2] - r[0] - 0.008) / 6.0;
            let gone = (k + tab * 3) % 5 == 0;
            let tr = [x0, r[1] + (r[3] - r[1]) * 0.76, x0 + (r[2] - r[0] - 0.008) / 6.0 - 0.002, r[3] - 0.003];
            if gone {
                let nn = t.n;
                for y in (tr[1] * n) as usize..((tr[3] + 0.003) * n) as usize {
                    for x in (tr[0] * n) as usize..((tr[2] + 0.002) * n) as usize {
                        if y < nn && x < nn {
                            t.a[y * nn + x] = 0.0;
                        }
                    }
                }
            } else {
                rect(t, [tr[2], tr[1], tr[2] + 1.5 / 1024.0, tr[3]], [0.3, 0.3, 0.3], 0.4, 0.8);
            }
        }
    }
    t.bump = 1.6;
}

fn gen_layer(id: u8, n: usize) -> Tex {
    let mut t = Tex::new(n);
    let mut rng = Rng::new(1000 + id as u64 * 77);
    match id {
        L_DECALS => {
            t = Tex::clear_cutout(n, [0.86, 0.86, 0.82]);
            decals(&mut t);
        }
        L_WHITE => {
            t.fill(|_, _| ([1.0; 3], 0.5, 0.5));
            t.bump = 0.0;
        }
        L_PAINT => {
            // vehicle paint: almost uniform with faint orange-peel, dust and fine scratches
            t.fill(|u, v| {
                let n1 = fbm2(u * 6.0, v * 6.0, 4, 3, 6);
                let n2 = fbm2(u * 48.0, v * 48.0, 2, 5, 48);
                let c = 0.94 + n1 * 0.06;
                ([c, c, c], 0.5 + n2 * 0.06, 0.4 + n1 * 0.12)
            });
            for _ in 0..500 {
                let (x, y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let a = rng.range(-0.3, 0.3);
                let l = rng.range(8.0, 60.0);
                t.seg(x, y, x + a.cos() * l, y + a.sin() * l, 0.7, 0.7, [0.86, 0.86, 0.84], 0.46, 0.6);
            }
            t.bump = 0.25;
        }
        L_GRASS => {
            t.fill(|u, v| {
                let lo = fbm2(u * 4.0, v * 4.0, 3, 11, 4) * 0.5 + 0.5;
                let mid = fbm2(u * 17.0, v * 17.0, 3, 13, 17) * 0.5 + 0.5;
                let hi = fbm2(u * 90.0, v * 90.0, 2, 17, 90) * 0.5 + 0.5;
                let (f1, _, id) = worley2(u * 26.0, v * 26.0, 19, 26);
                let dark = [0.105, 0.17, 0.05];
                let midc = [0.20, 0.29, 0.085];
                let dry = [0.36, 0.34, 0.16];
                let mut c = mix3(dark, midc, saturate(mid * 1.3 - 0.1));
                c = mix3(c, dry, saturate((lo - 0.55) * 2.2) * 0.55 + (id - 0.8).max(0.0) * 1.2);
                let c = mul3(c, 0.65 + 0.5 * hi);
                let h = saturate(0.35 + mid * 0.4 + hi * 0.3 - f1 * 0.25);
                (c, h, 0.86)
            });
            // blades
            for _ in 0..9000 {
                let (x, y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let a = rng.range(0.0, 6.283);
                let l = rng.range(6.0, 22.0);
                let g = rng.range(0.7, 1.25);
                let col = if rng.chance(0.18) { [0.42 * g, 0.39 * g, 0.18 * g] } else { [0.17 * g, 0.29 * g, 0.07 * g] };
                t.seg(x, y, x + a.cos() * l, y + a.sin() * l, 2.0, 0.6, col, rng.range(0.55, 1.0), 0.8);
            }
            t.bump = 1.6;
        }
        L_FOREST => {
            t.fill(|u, v| {
                let lo = fbm2(u * 3.0, v * 3.0, 3, 21, 3) * 0.5 + 0.5;
                let mid = fbm2(u * 22.0, v * 22.0, 3, 23, 22) * 0.5 + 0.5;
                let hi = fbm2(u * 110.0, v * 110.0, 2, 27, 110) * 0.5 + 0.5;
                let soil = [0.15, 0.105, 0.065];
                let litter = [0.27, 0.185, 0.10];
                let moss = [0.13, 0.20, 0.055];
                let mut c = mix3(soil, litter, saturate(mid * 1.4 - 0.1));
                c = mix3(c, moss, smoothstep(0.52, 0.72, lo) * 0.85);
                (mul3(c, 0.7 + 0.5 * hi), saturate(0.3 + mid * 0.45 + hi * 0.2), 0.9)
            });
            // needle litter, twigs, cones
            for _ in 0..14000 {
                let (x, y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let a = rng.range(0.0, 6.283);
                let l = rng.range(7.0, 19.0);
                let g = rng.range(0.7, 1.2);
                let col = if rng.chance(0.3) { [0.42 * g, 0.27 * g, 0.12 * g] } else { [0.30 * g, 0.20 * g, 0.10 * g] };
                t.seg(x, y, x + a.cos() * l, y + a.sin() * l, 1.3, 1.0, col, rng.range(0.5, 0.9), 0.85);
            }
            for _ in 0..90 {
                let (mut x, mut y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let mut a = rng.range(0.0, 6.283);
                let w = rng.range(2.5, 6.0);
                for _ in 0..rng.int(5) + 3 {
                    let l = rng.range(18.0, 45.0);
                    let (nx, ny) = (x + a.cos() * l, y + a.sin() * l);
                    t.seg(x, y, nx, ny, w, w * 0.85, [0.17, 0.125, 0.085], 1.0, 0.8);
                    x = nx;
                    y = ny;
                    a += rng.sf() * 0.5;
                }
            }
            for _ in 0..40 {
                let (x, y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                t.leaf(x, y, rng.range(18.0, 30.0), rng.range(10.0, 14.0), rng.range(0.0, 6.28), [0.21, 0.14, 0.085], 1.0, 0.8);
            }
            t.bump = 1.7;
        }
        L_DIRT => {
            t.fill(|u, v| {
                let lo = fbm2(u * 3.0, v * 3.0, 3, 31, 3) * 0.5 + 0.5;
                let mid = fbm2(u * 14.0, v * 14.0, 4, 33, 14) * 0.5 + 0.5;
                let hi = fbm2(u * 120.0, v * 120.0, 2, 37, 120) * 0.5 + 0.5;
                let (f1, f2, id) = worley2(u * 34.0, v * 34.0, 39, 34);
                let (g1, g2, _) = worley2(u * 9.0, v * 9.0, 41, 9);
                let base = mix3([0.17, 0.125, 0.08], [0.27, 0.21, 0.14], saturate(lo * 0.6 + mid * 0.6 - 0.1));
                // pebbles
                let peb = smoothstep(0.34, 0.2, f1) * smoothstep(0.84, 0.94, id);
                let pcol = mix3([0.13, 0.12, 0.105], [0.21, 0.195, 0.17], id);
                let crack = smoothstep(0.05, 0.0, g2 - g1) * 0.22 * smoothstep(0.45, 0.7, lo);
                let mut c = mix3(base, pcol, peb * 0.9);
                c = mul3(c, (0.78 + 0.34 * hi) * (1.0 - crack * 0.5));
                let h = saturate(0.4 + mid * 0.25 + hi * 0.12 + peb * 0.35 - crack * 0.3 + (f2 - f1) * 0.05);
                (c, h, lerp(0.88, 0.7, peb))
            });
            t.bump = 1.5;
        }
        L_MUD => {
            t.fill(|u, v| {
                let lo = fbm2(u * 3.0, v * 3.0, 3, 51, 3) * 0.5 + 0.5;
                let mid = fbm2(u * 9.0, v * 9.0, 4, 53, 9) * 0.5 + 0.5;
                let lump = ridged2(u * 6.0, v * 6.0, 3, 55, 6);
                let hi = fbm2(u * 70.0, v * 70.0, 2, 57, 70) * 0.5 + 0.5;
                let (f1, _, id) = worley2(u * 30.0, v * 30.0, 59, 30);
                let base = mix3([0.105, 0.066, 0.038], [0.215, 0.14, 0.082], saturate(mid * 0.9 + lo * 0.3 - 0.1));
                let peb = smoothstep(0.22, 0.12, f1) * smoothstep(0.95, 0.99, id);
                let c = mix3(mul3(base, 0.85 + 0.25 * hi), [0.27, 0.25, 0.22], peb * 0.8);
                let h = saturate(0.25 + mid * 0.35 + lump * 0.3 + hi * 0.05 + peb * 0.2);
                // low spots are wetter
                (c, h, lerp(0.22, 0.62, smoothstep(0.35, 0.75, h)))
            });
            t.bump = 1.3;
        }
        L_ROCK => {
            // gravel and scree: two sizes of rounded stones bedded in grit
            t.fill(|u, v| {
                let lo = fbm2(u * 3.0, v * 3.0, 4, 61, 3) * 0.5 + 0.5;
                let mid = fbm2(u * 15.0, v * 15.0, 4, 63, 15) * 0.5 + 0.5;
                let hi = fbm2(u * 100.0, v * 100.0, 2, 67, 100) * 0.5 + 0.5;
                let warp = fbm2(u * 9.0, v * 9.0, 2, 65, 9) * 0.25;
                let (f1, _, id) = worley2(u * 19.0 + warp, v * 19.0 + warp, 69, 19);
                let (s1, _, sid) = worley2(u * 47.0, v * 47.0, 71, 47);
                let big = smoothstep(0.46, 0.2, f1) * smoothstep(0.25, 0.5, id + lo * 0.3);
                let small = smoothstep(0.42, 0.18, s1) * smoothstep(0.2, 0.4, sid);
                let grit = mix3([0.1, 0.085, 0.07], [0.19, 0.17, 0.15], mid);
                let scol = mix3([0.17, 0.165, 0.155], [0.33, 0.31, 0.28], sid);
                let bcol = mix3([0.2, 0.19, 0.175], [0.36, 0.345, 0.32], id);
                let mut c = mix3(grit, scol, small * 0.9);
                c = mix3(c, mix3(bcol, [0.3, 0.26, 0.2], smoothstep(0.6, 0.9, mid) * 0.5), big);
                let lichen = smoothstep(0.66, 0.82, lo) * big;
                c = mix3(c, [0.27, 0.3, 0.17], lichen * 0.35);
                let dome = (1.0 - (f1 / 0.46).min(1.0).powi(2)).max(0.0).sqrt();
                let h = saturate(0.15 + small * 0.2 * (1.0 - big) + big * (0.3 + 0.5 * dome) + mid * 0.08);
                (mul3(c, 0.8 + 0.3 * hi), h, 0.82)
            });
            t.bump = 2.0;
        }
        L_BARK_SPRUCE | L_BARK_PINE => {
            let pine = id == L_BARK_PINE;
            // dark furrows as the base, raised plates painted on top as long vertical strokes
            let (plate, furrow) = if pine { ([0.34, 0.2, 0.115], [0.07, 0.045, 0.035]) } else { ([0.2, 0.165, 0.135], [0.055, 0.045, 0.04]) };
            t.fill(|u, v| {
                let hi = fbm2(u * 40.0, v * 40.0, 3, 87, 40) * 0.5 + 0.5;
                (mul3(furrow, 0.7 + 0.6 * hi), 0.1 + hi * 0.1, 0.92)
            });
            let n_plates = if pine { 520 } else { 900 };
            for _ in 0..n_plates {
                let (mut x, mut y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let wdt = if pine { rng.range(20.0, 44.0) } else { rng.range(10.0, 24.0) };
                let g = rng.range(0.7, 1.3);
                let col = mul3(plate, g);
                let hgt = rng.range(0.55, 1.0);
                let segs = rng.int(4) + 2;
                for _ in 0..segs {
                    let l = if pine { rng.range(40.0, 110.0) } else { rng.range(25.0, 70.0) };
                    let nx = x + rng.sf() * wdt * 0.35;
                    let ny = y + l;
                    t.seg(x, y, nx, ny, wdt, wdt * rng.range(0.7, 1.0), col, hgt, 0.88);
                    x = nx;
                    y = ny;
                }
            }
            // fine flakes
            for _ in 0..2500 {
                let (x, y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let g = rng.range(0.6, 1.4);
                t.seg(x, y, x + rng.sf() * 3.0, y + rng.range(6.0, 22.0), 2.5, 1.5, mul3(plate, g * 0.9), rng.range(0.6, 1.0), 0.9);
            }
            t.bump = 2.4;
        }
        L_BARK_BIRCH => {
            t.fill(|u, v| {
                let lo = fbm2(u * 4.0, v * 4.0, 3, 91, 4) * 0.5 + 0.5;
                let band = fbm2(u * 3.0, v * 40.0, 3, 93, 3) * 0.5 + 0.5;
                let hi = fbm2(u * 80.0, v * 80.0, 2, 95, 80) * 0.5 + 0.5;
                let w = 0.56 + lo * 0.14 + band * 0.07;
                ([w, w * 0.985, w * 0.94], 0.5 + band * 0.1 + hi * 0.05, 0.62)
            });
            // lenticels: short horizontal dashes
            for _ in 0..900 {
                let (x, y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let l = rng.range(8.0, 46.0);
                let g = rng.range(0.1, 0.3);
                t.seg(x, y, x + l, y + rng.sf() * 1.5, rng.range(1.5, 3.2), 1.0, [g, g * 0.95, g * 0.9], 0.2, 0.85);
            }
            // black scars
            for _ in 0..26 {
                let (x, y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let wdt = rng.range(30.0, 90.0);
                for k in 0..6 {
                    let f = k as f32 / 5.0;
                    let ww = wdt * (1.0 - (f - 0.5).abs() * 1.6).max(0.1);
                    t.seg(x - ww * 0.5, y + f * 26.0, x + ww * 0.5, y + f * 26.0 + rng.sf() * 3.0, 7.0, 5.0, [0.06, 0.055, 0.05], 0.9, 0.9);
                }
            }
            t.bump = 1.4;
        }
        L_SPRUCE | L_SPRUCE_FAR => {
            t = Tex::clear_cutout(n, [0.08, 0.14, 0.06]);
            let far = id == L_SPRUCE_FAR;
            // A spruce bough seen from above: main twig bottom-centre to the top, side twigs, dense needles.
            let needle = |t: &mut Tex, rng: &mut Rng, x0: f32, y0: f32, x1: f32, y1: f32, len: f32, bright: f32| {
                let (dx, dy) = (x1 - x0, y1 - y0);
                let l = (dx * dx + dy * dy).sqrt().max(1.0);
                let (tx, ty) = (dx / l, dy / l);
                let steps = (l / if far { 3.0 } else { 2.0 }) as i32;
                for s in 0..steps {
                    let f = s as f32 / steps as f32;
                    let (px, py) = (x0 + dx * f, y0 + dy * f);
                    for side in [-1.0f32, 1.0] {
                        let a = side * rng.range(0.7, 1.15);
                        let (ca, sa) = (a.cos(), a.sin());
                        let (nx, ny) = (tx * ca - ty * sa, tx * sa + ty * ca);
                        let nl = len * rng.range(0.7, 1.15) * (1.0 - f * 0.35);
                        let g = rng.range(0.65, 1.2) * bright * (0.8 + 0.5 * f);
                        let col = [0.075 * g, 0.175 * g + 0.03 * f, 0.07 * g];
                        t.seg(px, py, px + nx * nl, py + ny * nl, if far { 4.4 } else { 3.2 }, 1.2, col, 0.6 + 0.4 * rng.f(), 0.6);
                    }
                }
                t.seg(x0, y0, x1, y1, 3.0, 1.5, [0.20, 0.14, 0.09], 1.0, 0.8);
            };
            let top = 34.0;
            let bottom = 1010.0;
            let count = 15;
            for k in 0..count {
                let f = (k as f32 + 0.6) / count as f32;
                let y = lerp(bottom - 40.0, top + 50.0, f);
                for side in [-1.0f32, 1.0] {
                    let len = (1.0 - f).powf(0.75) * 400.0 * rng.range(0.82, 1.08) + 50.0;
                    let ang = rng.range(0.85, 1.12);
                    let (x1, y1) = (512.0 + side * ang.sin() * len, y - ang.cos() * len);
                    needle(&mut t, &mut rng, 512.0, y, x1, y1, 25.0, 1.0);
                    // secondary twigs
                    let subs = (len / 75.0) as i32;
                    for s in 1..=subs {
                        let sf = s as f32 / (subs as f32 + 1.0);
                        let (bx, by) = (lerp(512.0, x1, sf), lerp(y, y1, sf));
                        let sl = len * 0.33 * (1.0 - sf * 0.5) * rng.range(0.7, 1.2);
                        for s2 in [-1.0f32, 1.0] {
                            let a2 = ang * side + s2 * rng.range(0.5, 0.8);
                            needle(&mut t, &mut rng, bx, by, bx + a2.sin() * sl, by - a2.cos() * sl, 21.0, 1.1);
                        }
                    }
                }
            }
            needle(&mut t, &mut rng, 512.0, bottom, 512.0, top, 20.0, 1.0);
            t.seg(512.0, 1024.0, 512.0, 300.0, 9.0, 3.0, [0.19, 0.13, 0.085], 1.0, 0.8);
            t.bump = 1.2;
        }
        L_PINE => {
            t = Tex::clear_cutout(n, [0.10, 0.17, 0.07]);
            // branching twig with tufts of long needles
            let tuft = |t: &mut Tex, rng: &mut Rng, x: f32, y: f32, dir: f32, size: f32| {
                for _ in 0..170 {
                    let a = dir + rng.sf() * 1.5;
                    let l = size * rng.range(0.55, 1.1);
                    let g = rng.range(0.7, 1.25);
                    t.seg(x, y, x + a.sin() * l, y - a.cos() * l, 3.8, 1.3, [0.115 * g, 0.215 * g, 0.085 * g], rng.range(0.5, 1.0), 0.55);
                }
            };
            let branch = |t: &mut Tex, rng: &mut Rng, x0: f32, y0: f32, dir: f32, len: f32| {
                let (x1, y1) = (x0 + dir.sin() * len, y0 - dir.cos() * len);
                t.seg(x0, y0, x1, y1, 7.0, 4.0, [0.26, 0.17, 0.10], 1.0, 0.85);
                tuft(t, rng, x1, y1, dir, 150.0);
                tuft(t, rng, lerp(x0, x1, 0.6), lerp(y0, y1, 0.6), dir + 0.6, 125.0);
                tuft(t, rng, lerp(x0, x1, 0.6), lerp(y0, y1, 0.6), dir - 0.6, 125.0);
                tuft(t, rng, lerp(x0, x1, 0.3), lerp(y0, y1, 0.3), dir + 0.9, 100.0);
                tuft(t, rng, lerp(x0, x1, 0.3), lerp(y0, y1, 0.3), dir - 0.9, 100.0);
            };
            t.seg(512.0, 1024.0, 512.0, 420.0, 12.0, 6.0, [0.25, 0.16, 0.10], 1.0, 0.85);
            branch(&mut t, &mut rng, 512.0, 520.0, 0.0, 300.0);
            branch(&mut t, &mut rng, 512.0, 820.0, -0.75, 300.0);
            branch(&mut t, &mut rng, 512.0, 800.0, 0.8, 310.0);
            branch(&mut t, &mut rng, 512.0, 640.0, -0.55, 330.0);
            branch(&mut t, &mut rng, 512.0, 620.0, 0.5, 320.0);
            t.bump = 1.0;
        }
        L_BIRCH | L_BUSH | L_ROWAN => {
            let bush = id == L_BUSH || id == L_ROWAN;
            t = Tex::clear_cutout(n, if bush { [0.12, 0.2, 0.06] } else { [0.2, 0.3, 0.07] });
            // twigs
            let mut tips: Vec<(f32, f32, f32)> = Vec::new();
            let mut stack = vec![(512.0f32, 1024.0f32, 0.0f32, 400.0f32, 8.0f32, 0)];
            while let Some((x, y, a, len, w, depth)) = stack.pop() {
                let (x1, y1) = (x + a.sin() * len, y - a.cos() * len);
                t.seg(x, y, x1, y1, w, w * 0.6, [0.17, 0.12, 0.09], 0.5, 0.8);
                let steps = (len / 22.0) as i32;
                for s in 0..=steps {
                    let f = s as f32 / steps.max(1) as f32;
                    tips.push((lerp(x, x1, f), lerp(y, y1, f), a));
                }
                if depth < 4 {
                    let kids = if depth == 0 { 5 } else { 3 };
                    for k in 0..kids {
                        let f = (k as f32 + 0.5) / kids as f32;
                        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
                        let na = a + side * rng.range(0.55, 1.15);
                        stack.push((lerp(x, x1, 0.2 + 0.8 * f), lerp(y, y1, 0.2 + 0.8 * f), na, len * rng.range(0.5, 0.72), w * 0.6, depth + 1));
                    }
                    stack.push((x1, y1, a + rng.sf() * 0.3, len * 0.6, w * 0.6, depth + 1));
                }
            }
            let tips2 = tips.clone();
            for (x, y, a) in tips {
                if rng.chance(if bush { 0.25 } else { 0.5 }) {
                    continue;
                }
                for _ in 0..if bush { 2 } else { 1 } {
                    let la = a + rng.sf() * 1.6;
                    let d = rng.range(6.0, 34.0);
                    let (lx, ly) = (x + la.sin() * d, y - la.cos() * d);
                    if !(6.0..1018.0).contains(&lx) || !(6.0..1018.0).contains(&ly) {
                        continue;
                    }
                    let g = rng.range(0.7, 1.25);
                    let col = if bush {
                        [0.14 * g, 0.27 * g, 0.07 * g]
                    } else if rng.chance(0.1) {
                        [0.46 * g, 0.44 * g, 0.10 * g]
                    } else {
                        [0.24 * g, 0.40 * g, 0.09 * g]
                    };
                    let (len, wid) = if bush { (rng.range(44.0, 64.0), rng.range(20.0, 28.0)) } else { (rng.range(30.0, 44.0), rng.range(22.0, 30.0)) };
                    t.leaf(lx, ly, len, wid, -la + std::f32::consts::FRAC_PI_2 + std::f32::consts::PI, col, rng.range(0.5, 1.0), 0.5);
                }
            }
            if id == L_ROWAN {
                // clusters of red berries
                for k in 0..46 {
                    let (x, y, _) = tips2[(k * 37 + 11) % tips2.len()];
                    for _ in 0..9 {
                        let (bx, by) = (x + rng.sf() * 16.0, y + rng.sf() * 14.0 + 10.0);
                        if (8.0..1016.0).contains(&bx) && (8.0..1016.0).contains(&by) {
                            let g = rng.range(0.8, 1.2);
                            t.leaf(bx, by, 11.0, 11.0, 0.0, [0.5 * g, 0.045 * g, 0.03 * g], 1.0, 0.4);
                        }
                    }
                }
            }
            t.bump = 0.9;
        }
        L_LARCH => {
            t = Tex::clear_cutout(n, [0.16, 0.27, 0.08]);
            // a larch spray: thin twigs carrying soft rosettes of short needles
            let mut twig = |t: &mut Tex, rng: &mut Rng, x0: f32, y0: f32, x1: f32, y1: f32| {
                t.seg(x0, y0, x1, y1, 4.0, 2.0, [0.22, 0.16, 0.1], 0.8, 0.8);
                let l = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
                let steps = (l / 24.0) as i32;
                for s in 1..=steps {
                    let f = s as f32 / steps as f32;
                    let (px, py) = (lerp(x0, x1, f) + rng.sf() * 5.0, lerp(y0, y1, f) + rng.sf() * 5.0);
                    for _ in 0..16 {
                        let a = rng.range(0.0, 6.283);
                        let nl = rng.range(16.0, 30.0);
                        let g = rng.range(0.75, 1.25);
                        t.seg(px, py, px + a.cos() * nl, py + a.sin() * nl, 2.6, 1.0, [0.15 * g, 0.29 * g, 0.075 * g], rng.range(0.5, 1.0), 0.55);
                    }
                }
            };
            twig(&mut t, &mut rng, 512.0, 1024.0, 512.0, 40.0);
            for k in 0..9 {
                let f = (k as f32 + 0.5) / 9.0;
                let y = lerp(960.0, 120.0, f);
                for side in [-1.0f32, 1.0] {
                    let len = (1.0 - f).powf(0.7) * 380.0 + 60.0;
                    let ang = rng.range(0.9, 1.25);
                    twig(&mut t, &mut rng, 512.0, y, 512.0 + side * ang.sin() * len, y - ang.cos() * len);
                }
            }
            t.bump = 1.0;
        }
        L_CONCRETE => {
            t.fill(|u, v| {
                let lo = fbm2(u * 3.0, v * 3.0, 4, 221, 3) * 0.5 + 0.5;
                let mid = fbm2(u * 17.0, v * 17.0, 3, 223, 17) * 0.5 + 0.5;
                let hi = fbm2(u * 130.0, v * 130.0, 2, 227, 130) * 0.5 + 0.5;
                let (f1, _, id) = worley2(u * 60.0, v * 60.0, 229, 60);
                let pore = smoothstep(0.16, 0.06, f1) * smoothstep(0.75, 0.9, id);
                let streak = fbm2(u * 26.0, v * 2.0, 3, 231, 2) * 0.5 + 0.5;
                let base = mix3([0.27, 0.27, 0.26], [0.43, 0.42, 0.4], lo * 0.5 + mid * 0.5);
                let mut c = mul3(base, (0.82 + 0.3 * hi) * (1.0 - pore * 0.5));
                c = mix3(c, [0.16, 0.15, 0.12], smoothstep(0.62, 0.9, streak) * 0.45);
                c = mix3(c, [0.2, 0.25, 0.14], smoothstep(0.7, 0.9, lo) * smoothstep(0.5, 0.8, mid) * 0.35);
                (c, saturate(0.55 + mid * 0.2 + hi * 0.1 - pore * 0.5), 0.85)
            });
            t.bump = 1.6;
        }
        L_GRASS_CARD => {
            t = Tex::clear_cutout(n, [0.2, 0.3, 0.08]);
            // 2x2 atlas: [0,0] meadow tuft, [1,0] tall seed grass, [0,1] fern, [1,1] fireweed
            // tile 0: meadow tuft
            for _ in 0..150 {
                let x0 = 256.0 + rng.sf() * 70.0;
                let a = rng.sf() * 0.5 + (x0 - 256.0) / 150.0;
                let l = rng.range(200.0, 470.0);
                let g = rng.range(0.7, 1.25);
                let col = if rng.chance(0.1) { [0.36 * g, 0.36 * g, 0.14 * g] } else { [0.13 * g, 0.27 * g, 0.06 * g] };
                let mut p = (x0, 512.0f32);
                let mut ang = a;
                let segs = 5;
                for s in 0..segs {
                    let f = s as f32 / segs as f32;
                    let np = (p.0 + ang.sin() * l / segs as f32, p.1 - ang.cos() * l / segs as f32);
                    if np.0 < 8.0 || np.0 > 504.0 || np.1 < 6.0 {
                        break;
                    }
                    let shade = 0.55 + 0.6 * f;
                    t.seg(p.0, p.1, np.0, np.1, 6.5 * (1.0 - f * 0.75), 6.5 * (1.0 - (f + 0.2) * 0.75).max(0.1), mul3(col, shade), 0.5 + 0.5 * f, 0.6);
                    p = np;
                    ang += a.signum() * 0.07 + rng.sf() * 0.05;
                }
            }
            // tile 1: tall grass with seed heads
            for _ in 0..90 {
                let x0 = 768.0 + rng.sf() * 60.0;
                let a = rng.sf() * 0.3 + (x0 - 768.0) / 200.0;
                let l = rng.range(280.0, 490.0);
                let g = rng.range(0.75, 1.2);
                let stem = [0.2 * g, 0.31 * g, 0.1 * g];
                let (x1, y1) = (x0 + a.sin() * l, 512.0 - a.cos() * l);
                if x1 < 524.0 || x1 > 1016.0 || y1 < 8.0 {
                    continue;
                }
                t.seg(x0, 512.0, x1, y1, 4.0, 2.2, stem, 0.7, 0.6);
                if rng.chance(0.4) {
                    // seed head
                    for k in 0..4 {
                        let f = k as f32 / 4.0;
                        let (hx, hy) = (lerp(x1, x0, f * 0.14), lerp(y1, 512.0, f * 0.14));
                        t.leaf(hx + rng.sf() * 3.0, hy, 15.0, 5.0, 1.57 + rng.sf() * 0.4, [0.34 * g, 0.35 * g, 0.17 * g], 1.0, 0.7);
                    }
                } else {
                    t.seg(lerp(x0, x1, 0.3), lerp(512.0, y1, 0.3), lerp(x0, x1, 0.6) + rng.sf() * 60.0, lerp(512.0, y1, 0.75), 7.0, 1.0, [0.16 * g, 0.31 * g, 0.07 * g], 0.6, 0.6);
                }
            }
            // tile 2: fern fronds
            for k in 0..7 {
                let a = (k as f32 - 3.0) * 0.33 + rng.sf() * 0.08;
                let l = rng.range(330.0, 470.0);
                let (x0, y0) = (256.0, 1024.0);
                let g = rng.range(0.8, 1.15);
                let mut p = (x0, y0);
                let segs = 22;
                for s in 0..segs {
                    let f = s as f32 / segs as f32;
                    let ang = a * (1.0 + f * 0.9);
                    let np = (p.0 + ang.sin() * l / segs as f32, p.1 - ang.cos() * l / segs as f32);
                    t.seg(p.0, p.1, np.0, np.1, 4.0, 3.0, [0.2 * g, 0.26 * g, 0.08 * g], 0.6, 0.6);
                    // pinnae
                    let pl = 62.0 * (1.0 - f).powf(0.6) * (0.3 + 0.7 * (f * 6.0).min(1.0));
                    for side in [-1.0f32, 1.0] {
                        let pa = ang + side * 1.25;
                        let (cx, cy) = (np.0 + pa.sin() * pl * 0.5, np.1 - pa.cos() * pl * 0.5);
                        if cx > 8.0 && cx < 504.0 && cy > 520.0 && cy < 1016.0 {
                            t.leaf(cx, cy, pl, 15.0, -pa + std::f32::consts::FRAC_PI_2 + std::f32::consts::PI, [0.12 * g, 0.27 * g, 0.06 * g], 0.8, 0.5);
                        }
                    }
                    p = np;
                    if p.0 < 10.0 || p.0 > 502.0 || p.1 < 524.0 {
                        break;
                    }
                }
            }
            // tile 3: fireweed (pink flower spikes) and leaves
            for k in 0..6 {
                let x0 = 768.0 + (k as f32 - 2.5) * 62.0 + rng.sf() * 14.0;
                let a = rng.sf() * 0.12;
                let l = rng.range(380.0, 480.0);
                let (x1, y1) = (x0 + a.sin() * l, 1024.0 - a.cos() * l);
                t.seg(x0, 1024.0, x1, y1, 5.0, 2.5, [0.22, 0.30, 0.10], 0.7, 0.6);
                for s in 0..26 {
                    let f = s as f32 / 26.0;
                    let (px, py) = (lerp(x0, x1, f), lerp(1024.0, y1, f));
                    let side = if s % 2 == 0 { 1.0 } else { -1.0 };
                    if f < 0.6 {
                        let la = side * rng.range(0.9, 1.3);
                        t.leaf(px + la.sin() * 26.0, py - la.cos() * 26.0, 56.0, 11.0, -la + std::f32::consts::FRAC_PI_2 + std::f32::consts::PI, [0.13, 0.27, 0.07], 0.7, 0.5);
                    } else {
                        let g = rng.range(0.8, 1.2);
                        for _ in 0..2 {
                            t.leaf(px + side * rng.range(4.0, 17.0), py + rng.sf() * 6.0, 17.0, 13.0, rng.range(0.0, 6.28), [0.72 * g, 0.20 * g, 0.50 * g], 1.0, 0.6);
                        }
                    }
                }
            }
            t.bump = 0.8;
        }
        L_PLANKS => {
            t.fill(|u, v| {
                let boards = 8.0;
                let bi = (u * boards).floor();
                let bu = (u * boards).fract();
                let hsh = h01(hash2i(bi as i32, 3, 7));
                let grain = fbm2(u * 60.0 + hsh * 20.0, v * 4.0 + hsh * 9.0, 4, 101, 4) * 0.5 + 0.5;
                let fine = fbm2(u * 200.0, v * 9.0, 2, 103, 8) * 0.5 + 0.5;
                let gap = smoothstep(0.0, 0.035, bu) * smoothstep(1.0, 0.965, bu);
                let base = mix3([0.30, 0.255, 0.21], [0.47, 0.42, 0.36], hsh * 0.7 + grain * 0.3);
                let c = mul3(base, (0.72 + 0.4 * grain) * (0.85 + 0.2 * fine) * (0.25 + 0.75 * gap));
                (c, saturate(gap * (0.6 + grain * 0.3 + fine * 0.1)), 0.85)
            });
            // knots
            for _ in 0..22 {
                let (x, y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                t.leaf(x, y, rng.range(22.0, 40.0), rng.range(12.0, 18.0), 1.57, [0.16, 0.115, 0.085], 0.5, 0.8);
            }
            t.bump = 2.0;
        }
        L_LOGS => {
            // u along the log, v across one log diameter (rounded shading comes from geometry)
            t.fill(|u, v| {
                let grain = fbm2(u * 5.0, v * 46.0, 4, 111, 5) * 0.5 + 0.5;
                let fine = fbm2(u * 14.0, v * 190.0, 2, 113, 14) * 0.5 + 0.5;
                let lo = fbm2(u * 3.0, v * 3.0, 2, 115, 3) * 0.5 + 0.5;
                let base = mix3([0.26, 0.19, 0.13], [0.44, 0.34, 0.24], grain * 0.6 + lo * 0.4);
                (mul3(base, 0.75 + 0.35 * fine), saturate(0.3 + grain * 0.5 + fine * 0.2), 0.86)
            });
            // long cracks
            for _ in 0..80 {
                let (x, y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let l = rng.range(80.0, 420.0);
                t.seg(x, y, x + l, y + rng.sf() * 6.0, rng.range(1.5, 4.0), 0.8, [0.09, 0.065, 0.05], 0.0, 0.9);
            }
            t.bump = 2.0;
            // cracks should dent: invert their height contribution
            t.ao_strength = 1.4;
        }
        L_LOG_END => {
            t.fill(|u, v| {
                let (dx, dy) = (u - 0.5, v - 0.5);
                let warp = fbm2(u * 5.0, v * 5.0, 2, 121, 0) * 0.02;
                let r = (dx * dx + dy * dy).sqrt() + warp;
                let rings = ((r * 95.0).sin() * 0.5 + 0.5).powf(0.6);
                let fine = fbm2(u * 90.0, v * 90.0, 2, 123, 0) * 0.5 + 0.5;
                let ang = dy.atan2(dx);
                let crack = smoothstep(0.03, 0.0, ((ang * 3.0 + 0.5).sin()).abs()) * smoothstep(0.05, 0.3, r) * 0.6;
                let base = mix3([0.50, 0.38, 0.24], [0.68, 0.56, 0.38], rings);
                let dark = smoothstep(0.38, 0.5, r);
                let c = mix3(mul3(base, (0.8 + 0.25 * fine) * (1.0 - crack)), [0.22, 0.16, 0.11], dark);
                (c, saturate(0.5 + rings * 0.2 - crack * 0.5), 0.8)
            });
            t.bump = 1.2;
        }
        L_ROOF => {
            // weathered corrugated asbestos-cement sheet with moss and stains; ridges run along v
            t.fill(|u, v| {
                let wave = (u * 16.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                let sheet = smoothstep(0.0, 0.012, (v * 3.0).fract()) * smoothstep(0.0, 0.004, (u * 2.0).fract());
                let lo = fbm2(u * 4.0, v * 4.0, 4, 131, 4) * 0.5 + 0.5;
                let streak = fbm2(u * 40.0, v * 3.0, 3, 133, 3) * 0.5 + 0.5;
                let hi = fbm2(u * 100.0, v * 100.0, 2, 135, 100) * 0.5 + 0.5;
                let base = mix3([0.33, 0.34, 0.33], [0.50, 0.50, 0.47], lo * 0.6 + streak * 0.4);
                let moss = smoothstep(0.55, 0.78, fbm2(u * 9.0, v * 9.0, 3, 137, 9) * 0.5 + 0.5 + (1.0 - wave) * 0.15);
                let mut c = mix3(base, [0.20, 0.25, 0.10], moss * 0.8);
                c = mix3(c, [0.36, 0.22, 0.12], smoothstep(0.7, 0.9, streak) * 0.4);
                (mul3(c, (0.8 + 0.25 * hi) * (0.55 + 0.45 * sheet) * (0.8 + 0.2 * wave)), saturate(wave * 0.75 + hi * 0.06 + moss * 0.1) * sheet, lerp(0.75, 0.95, moss))
            });
            t.bump = 3.0;
        }
        L_BRICK => {
            t.fill(|u, v| {
                let rows = 12.0;
                let row = (v * rows).floor();
                let off = if (row as i32) % 2 == 0 { 0.0 } else { 0.5 };
                let cols = 5.0;
                let bu = (u * cols + off).fract();
                let bv = (v * rows).fract();
                let bid = h01(hash2i((u * cols + off).floor() as i32, row as i32, 9));
                let mortar = smoothstep(0.0, 0.04, bu) * smoothstep(1.0, 0.96, bu) * smoothstep(0.0, 0.09, bv) * smoothstep(1.0, 0.91, bv);
                let hi = fbm2(u * 80.0, v * 80.0, 3, 141, 80) * 0.5 + 0.5;
                let soot = fbm2(u * 3.0, v * 3.0, 3, 143, 3) * 0.5 + 0.5;
                let brick = mix3([0.42, 0.17, 0.11], [0.60, 0.27, 0.17], bid);
                let c = mix3([0.50, 0.48, 0.44], mul3(brick, 0.75 + 0.35 * hi), mortar);
                (mul3(c, 0.7 + 0.4 * soot), saturate(mortar * (0.7 + hi * 0.2) + 0.1), 0.88)
            });
            t.bump = 2.2;
        }
        L_PAINTED => {
            // peeling paint over wood: white where paint remains (tinted by vertex colour)
            t.fill(|u, v| {
                let grain = fbm2(u * 50.0, v * 4.0, 3, 151, 4) * 0.5 + 0.5;
                let peel = fbm2(u * 9.0, v * 9.0, 4, 153, 9) * 0.5 + 0.5 + fbm2(u * 40.0, v * 40.0, 2, 155, 40) * 0.12;
                let p = smoothstep(0.60, 0.66, peel);
                let wood = mul3([0.42, 0.36, 0.30], 0.7 + 0.4 * grain);
                let paint = mul3([0.92, 0.92, 0.90], 0.9 + 0.1 * grain);
                (mix3(paint, wood, p), saturate(0.7 - p * 0.3 + grain * 0.15), lerp(0.55, 0.85, p))
            });
            t.bump = 1.4;
        }
        L_RUST => {
            t.fill(|u, v| {
                let lo = fbm2(u * 5.0, v * 5.0, 4, 161, 5) * 0.5 + 0.5;
                let hi = fbm2(u * 60.0, v * 60.0, 3, 163, 60) * 0.5 + 0.5;
                let streak = fbm2(u * 30.0, v * 3.0, 3, 165, 3) * 0.5 + 0.5;
                let r = smoothstep(0.42, 0.68, lo * 0.7 + streak * 0.3 + hi * 0.1);
                let metal = [0.9, 0.9, 0.9];
                let rust = mix3([0.30, 0.13, 0.06], [0.52, 0.27, 0.11], hi);
                (mix3(metal, rust, r), saturate(0.5 + r * hi * 0.4), lerp(0.45, 0.9, r))
            });
            t.bump = 1.2;
        }
        L_RUBBER => {
            t.fill(|u, v| {
                let hi = fbm2(u * 120.0, v * 120.0, 2, 171, 120) * 0.5 + 0.5;
                let lo = fbm2(u * 6.0, v * 6.0, 3, 173, 6) * 0.5 + 0.5;
                let c = 0.75 + 0.3 * hi * lo;
                ([c, c, c], 0.5 + hi * 0.15, 0.82 + lo * 0.12)
            });
            t.bump = 0.6;
        }
        L_CANVAS => {
            t.fill(|u, v| {
                let wx = (u * 180.0 * std::f32::consts::PI).sin();
                let wy = (v * 180.0 * std::f32::consts::PI).sin();
                let weave = (wx * wy) * 0.5 + 0.5;
                let lo = fbm2(u * 5.0, v * 5.0, 4, 181, 5) * 0.5 + 0.5;
                let fold = fbm2(u * 2.0, v * 9.0, 3, 183, 2) * 0.5 + 0.5;
                let c = 0.72 + 0.2 * lo + 0.08 * weave;
                ([c, c, c * 0.98], saturate(0.4 + weave * 0.12 + fold * 0.35), 0.92)
            });
            t.bump = 1.5;
        }
        L_HAY => {
            t.fill(|u, v| {
                let lo = fbm2(u * 6.0, v * 6.0, 3, 191, 6) * 0.5 + 0.5;
                (mul3([0.42, 0.34, 0.15], 0.6 + 0.5 * lo), 0.2 + lo * 0.2, 0.9)
            });
            for _ in 0..9000 {
                let (x, y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let a = 1.57 + rng.sf() * 0.9;
                let l = rng.range(20.0, 70.0);
                let g = rng.range(0.7, 1.25);
                t.seg(x, y, x + a.cos() * l, y + a.sin() * l, 2.2, 1.6, [0.66 * g, 0.54 * g, 0.24 * g], rng.range(0.4, 1.0), 0.8);
            }
            t.bump = 2.0;
        }
        L_WATER_N => {
            // tileable ripple height field: normal map is derived from it
            t.fill(|u, v| {
                let h = fbm2(u * 6.0, v * 6.0, 4, 201, 6) * 0.5 + ridged2(u * 9.0, v * 9.0, 3, 203, 9) * 0.35;
                ([0.5; 3], saturate(0.5 + h * 0.5), 0.05)
            });
            t.bump = 2.4;
        }
        L_RADIATOR => {
            // a radiator core seen from the front: flat vertical tubes, close-set fins between them
            t.fill(|u, v| {
                let tube = ((u * 26.0).fract() - 0.5).abs();
                let fin = ((v * 150.0).fract() - 0.5).abs();
                let is_tube = smoothstep(0.34, 0.4, tube);
                let dent = smoothstep(0.55, 0.8, fbm2(u * 7.0, v * 7.0, 3, 271, 7) * 0.5 + 0.5);
                let h = lerp(0.25 + 0.5 * smoothstep(0.1, 0.4, fin) * (1.0 - dent * 0.7), 0.9, is_tube);
                let grime = fbm2(u * 5.0, v * 5.0, 3, 273, 5) * 0.5 + 0.5;
                let c = lerp(0.035, 0.12, h) * (0.6 + 0.6 * grime);
                ([c, c * 0.98, c * 0.95], h, 0.55)
            });
            t.bump = 2.0;
        }
        L_DRYMUD => {
            // sun-baked clay: polygonal plates with curled edges, split by deep and hairline cracks
            t.fill(|u, v| {
                let lo = fbm2(u * 3.0, v * 3.0, 3, 221, 3) * 0.5 + 0.5;
                let hi = fbm2(u * 90.0, v * 90.0, 2, 223, 90) * 0.5 + 0.5;
                let wx = fbm2(u * 8.0, v * 8.0, 3, 225, 8) * 0.055;
                let wy = fbm2(u * 8.0 + 3.7, v * 8.0 + 1.3, 3, 227, 8) * 0.055;
                let (f1, f2, id) = worley2(u * 8.0 + wx * 8.0, v * 8.0 + wy * 8.0, 229, 8);
                let (g1, g2, gid) = worley2(u * 23.0 + wx * 23.0, v * 23.0 + wy * 23.0, 231, 23);
                let e1 = f2 - f1;
                let e2 = g2 - g1;
                let big = smoothstep(0.05, 0.01, e1);
                let fine = smoothstep(0.05, 0.008, e2) * smoothstep(0.3, 0.75, gid + lo * 0.4) * 0.7;
                let crack = big.max(fine);
                // plates dish slightly: the rim stands proud of the middle
                let rim = smoothstep(0.42, 0.1, e1) * (1.0 - big);
                let plate = mix3([0.30, 0.235, 0.165], [0.42, 0.35, 0.26], saturate(id * 0.7 + lo * 0.5));
                let mut c = mul3(plate, 0.82 + 0.3 * hi + rim * 0.1);
                c = mix3(c, [0.075, 0.05, 0.032], crack * 0.92);
                let h = saturate(0.55 + rim * 0.18 + (id - 0.5) * 0.08 + hi * 0.05 - crack * 0.5);
                (c, h, lerp(0.93, 0.8, crack))
            });
            // dried tyre crumbs and a little grit
            for _ in 0..1600 {
                let (x, y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let g = rng.range(0.7, 1.15);
                let l = rng.range(1.0, 4.0);
                let a = rng.range(0.0, 6.283);
                t.seg(x, y, x + a.cos() * l, y + a.sin() * l, rng.range(2.0, 5.0), 2.0, [0.3 * g, 0.24 * g, 0.17 * g], rng.range(0.6, 0.8), 0.9);
            }
            t.bump = 2.2;
            t.ao_strength = 1.6;
        }
        L_LEAVES => {
            // last year's leaf fall over dark humus
            t.fill(|u, v| {
                let mid = fbm2(u * 18.0, v * 18.0, 3, 241, 18) * 0.5 + 0.5;
                let hi = fbm2(u * 100.0, v * 100.0, 2, 243, 100) * 0.5 + 0.5;
                (mul3(mix3([0.085, 0.06, 0.04], [0.16, 0.11, 0.065], mid), 0.75 + 0.5 * hi), 0.15 + mid * 0.2, 0.92)
            });
            for k in 0..5200 {
                let (x, y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let g = rng.range(0.65, 1.15);
                let r = rng.f();
                // deeper layers are older, browner and flatter
                let age = 1.0 - k as f32 / 5200.0;
                let col = if r < 0.34 + age * 0.3 {
                    [0.24 * g, 0.145 * g, 0.07 * g]
                } else if r < 0.62 + age * 0.2 {
                    [0.40 * g, 0.235 * g, 0.075 * g]
                } else if r < 0.9 {
                    [0.56 * g, 0.42 * g, 0.105 * g]
                } else if r < 0.96 {
                    [0.5 * g, 0.16 * g, 0.06 * g]
                } else {
                    [0.3 * g, 0.36 * g, 0.1 * g]
                };
                let len = rng.range(20.0, 34.0);
                t.leaf(x, y, len, len * rng.range(0.62, 0.86), rng.range(0.0, 6.283), col, lerp(0.95, 0.4, age) * rng.range(0.8, 1.0), rng.range(0.6, 0.85));
            }
            // twigs and the odd cone on top
            for _ in 0..70 {
                let (mut x, mut y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let mut a = rng.range(0.0, 6.283);
                let w = rng.range(2.0, 4.5);
                for _ in 0..rng.int(4) + 2 {
                    let l = rng.range(16.0, 40.0);
                    let (nx, ny) = (x + a.cos() * l, y + a.sin() * l);
                    t.seg(x, y, nx, ny, w, w * 0.8, [0.16, 0.115, 0.08], 1.0, 0.8);
                    x = nx;
                    y = ny;
                    a += rng.sf() * 0.6;
                }
            }
            t.bump = 1.5;
        }
        L_MOSS => {
            // cushions of feather moss with needles and lichen caught in it
            t.fill(|u, v| {
                let lo = fbm2(u * 3.0, v * 3.0, 3, 251, 3) * 0.5 + 0.5;
                let mid = fbm2(u * 14.0, v * 14.0, 3, 253, 14) * 0.5 + 0.5;
                let hi = fbm2(u * 120.0, v * 120.0, 2, 255, 120) * 0.5 + 0.5;
                let (f1, _, id) = worley2(u * 13.0 + mid * 0.5, v * 13.0 + lo * 0.5, 259, 13);
                let (g1, _, gid) = worley2(u * 31.0, v * 31.0, 263, 31);
                let (s1, _, _) = worley2(u * 90.0, v * 90.0, 261, 90);
                // rounded cushions of two sizes, each its own shade of green
                let cushion = (1.0 - smoothstep(0.0, 0.8, f1)).max((1.0 - smoothstep(0.0, 0.7, g1)) * 0.7);
                let star = smoothstep(0.5, 0.1, s1);
                let deep = [0.045, 0.085, 0.02];
                let lush = mix3([0.10, 0.19, 0.04], [0.16, 0.25, 0.055], id * 0.6 + gid * 0.4);
                let gold = [0.25, 0.28, 0.07];
                let mut c = mix3(deep, lush, saturate(cushion * 1.1 + star * 0.25));
                c = mix3(c, gold, smoothstep(0.6, 0.95, id * 0.5 + lo * 0.6) * 0.45 * cushion);
                // grey-green reindeer lichen in the drier spots
                c = mix3(c, [0.36, 0.40, 0.33], smoothstep(0.74, 0.9, mid * 0.5 + lo * 0.6) * 0.6 * star);
                (mul3(c, 0.7 + 0.55 * hi), saturate(0.25 + cushion * 0.5 + star * 0.15 + hi * 0.1), 0.95)
            });
            for _ in 0..2600 {
                let (x, y) = (rng.range(0.0, 1024.0), rng.range(0.0, 1024.0));
                let a = rng.range(0.0, 6.283);
                let l = rng.range(7.0, 17.0);
                let g = rng.range(0.7, 1.2);
                t.seg(x, y, x + a.cos() * l, y + a.sin() * l, 1.2, 0.9, [0.3 * g, 0.2 * g, 0.1 * g], rng.range(0.7, 1.0), 0.85);
            }
            t.bump = 1.9;
        }
        _ => {}
    }
    t
}

/// Photographed surfaces (colour, normal + roughness, height + occlusion) for the layers that have them.
fn photo_source(id: u8) -> Option<[&'static [u8]; 3]> {
    macro_rules! tex {
        ($n:literal) => {
            Some([include_bytes!(concat!("../assets/textures/", $n, "_a.jpg")), include_bytes!(concat!("../assets/textures/", $n, "_n.jpg")), include_bytes!(concat!("../assets/textures/", $n, "_h.jpg"))])
        };
    }
    match id {
        L_GRASS => tex!("grass"),
        L_FOREST => tex!("forest"),
        L_LEAVES => tex!("leaves"),
        L_DIRT => tex!("dirt"),
        L_MUD => tex!("mud"),
        L_ROCK => tex!("rock"),
        L_DRYMUD => tex!("drymud"),
        L_BARK_SPRUCE => tex!("bark_spruce"),
        L_BARK_PINE => tex!("bark_pine"),
        L_PLANKS => tex!("planks"),
        L_ROOF => tex!("roof"),
        L_BRICK => tex!("brick"),
        L_CONCRETE => tex!("concrete"),
        L_RUST => tex!("rust"),
        L_PAINTED => tex!("painted"),
        L_LOGS => tex!("logs"),
        L_HAY => tex!("hay"),
        L_CANVAS => tex!("canvas"),
        L_MOSS => tex!("moss"),
        L_RUBBER => tex!("rubber"),
        L_BARK_BIRCH => tex!("bark_birch"),
        L_STONE => tex!("stone"),
        L_TREAD => tex!("tread"),
        L_LEATHER => tex!("leather"),
        L_PAINT => tex!("paint"),
        L_DRYWALL => tex!("drywall"),
        L_ASPHALT => tex!("asphalt"),
        L_ASPHALT2 => tex!("asphalt2"),
        L_PAVING => tex!("paving"),
        L_CRACKED => tex!("cracked"),
        L_BRICK_RED => tex!("brick_red"),
        L_BRICK_PATCH => tex!("brick_patch"),
        L_PLASTER => tex!("plaster"),
        L_PLASTER_BRICK => tex!("plaster_brick"),
        L_PANEL => tex!("panel"),
        L_SLATE => tex!("slate"),
        L_RUSTPAINT => tex!("rustpaint"),
        L_DEBRIS => tex!("debris"),
        _ => None,
    }
}

/// Foliage cards composed from photographed leaves and twigs (colour + coverage).
fn foliage_source(id: u8) -> Option<&'static [u8]> {
    macro_rules! fol {
        ($n:literal) => {
            Some(include_bytes!(concat!("../assets/textures/fol_", $n, ".png")))
        };
    }
    match id {
        L_SPRUCE => fol!("spruce"),
        L_SPRUCE_FAR => fol!("spruce_far"),
        L_LARCH => fol!("larch"),
        L_PINE => fol!("pine"),
        L_BIRCH => fol!("birch"),
        L_BUSH => fol!("bush"),
        L_ROWAN => fol!("rowan"),
        L_BIRCH_FAR => fol!("birch_far"),
        L_PINE_FAR => fol!("pine_far"),
        L_GRASS_CARD => fol!("grass_card"),
        L_GRASS_CARD2 => fol!("grass_card2"),
        L_GRASS_CARD3 => fol!("grass_card3"),
        L_GROUND_A => fol!("ground_a"),
        L_GROUND_B => fol!("ground_b"),
        _ => None,
    }
}

fn foliage_layer(id: u8, res: usize, png: &[u8]) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let img = image::load_from_memory_with_format(png, image::ImageFormat::Png).expect("foliage").to_rgba8();
    let n = img.width() as usize;
    let to_lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    // keep the settings (bump strength and so on) of the drawn card this replaces
    let proto = gen_layer(match id {
        L_GRASS_CARD2 | L_GRASS_CARD3 | L_GROUND_A | L_GROUND_B => L_GRASS_CARD,
        L_BIRCH_FAR => L_BIRCH,
        L_PINE_FAR => L_PINE,
        _ => id,
    }, 64);
    // the drawn card's average colour: every tint in the game was chosen against it
    let (mut target, mut tw) = ([0.0f32; 3], 0.0f32);
    for (c, a) in proto.c.iter().zip(proto.a.iter()) {
        for ch in 0..3 {
            target[ch] += c[ch] * a;
        }
        tw += a;
    }
    let mut t = Tex::clear_cutout(res, [0.1, 0.16, 0.06]);
    t.bump = proto.bump;
    t.ao_strength = proto.ao_strength;
    let k = n / res.min(n);
    let (mut mean, mut mw) = ([0.0f32; 3], 0.0f32);
    for y in 0..res {
        for x in 0..res {
            // box filter down to the working size, weighting colour by coverage
            let (mut c, mut a, mut w) = ([0.0f32; 3], 0.0f32, 0.0f32);
            for ty in 0..k {
                for tx in 0..k {
                    let p = img.get_pixel(((x * n / res) + tx).min(n - 1) as u32, ((y * n / res) + ty).min(n - 1) as u32).0;
                    let pa = p[3] as f32 / 255.0;
                    for ch in 0..3 {
                        c[ch] += to_lin(p[ch] as f32 / 255.0) * pa;
                    }
                    a += pa;
                    w += 1.0;
                }
            }
            let i = y * res + x;
            if a > 0.0 {
                t.c[i] = [c[0] / a, c[1] / a, c[2] / a];
            }
            t.a[i] = a / w;
            for ch in 0..3 {
                mean[ch] += t.c[i][ch] * t.a[i];
            }
            mw += t.a[i];
            // relief from brightness: veins and the gaps between leaves read as depth
        }
    }
    // ground plants keep the brightness of the drawn cards they replaced (the grass tints were chosen
    // against those); tree leaves and needles are used exactly as photographed
    let tree = !matches!(id, L_GRASS_CARD | L_GRASS_CARD2 | L_GRASS_CARD3 | L_GROUND_A | L_GROUND_B);
    let mut gain = [1.0f32; 3];
    for ch in 0..3 {
        gain[ch] = (target[ch] / tw.max(1e-4)) / (mean[ch] / mw.max(1e-4)).max(1e-4);
    }
    let g_avg = (gain[0] + gain[1] + gain[2]) / 3.0;
    let l_mean = (0.3 * mean[0] + 0.55 * mean[1] + 0.15 * mean[2]) / mw.max(1e-4) * g_avg;
    for i in 0..res * res {
        if !tree {
            for ch in 0..3 {
                t.c[i][ch] *= lerp(gain[ch], g_avg, 0.55);
            }
            let l0 = (0.3 * t.c[i][0] + 0.55 * t.c[i][1] + 0.15 * t.c[i][2]).max(1e-4);
            let k = lerp(l_mean, l0, 0.8) / l0;
            for ch in 0..3 {
                t.c[i][ch] *= k;
            }
        }
        // relief from brightness: veins and the gaps between leaves read as depth
        let l = 0.3 * t.c[i][0] + 0.55 * t.c[i][1] + 0.15 * t.c[i][2];
        t.h[i] = saturate(l.sqrt() * 1.6) * t.a[i];
        t.r[i] = if tree { 0.5 } else { 0.62 };
    }
    t.finish()
}

/// Build a layer from photographs. The colour is rebalanced so that its average matches the
/// procedural texture it replaces: every tint in the game was chosen against those.
fn photo_layer(id: u8, res: usize, src: [&[u8]; 3]) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let load = |b: &[u8]| -> Vec<[f32; 3]> {
        let img = image::load_from_memory_with_format(b, image::ImageFormat::Jpeg).expect("texture").to_rgb8();
        let n = img.width() as usize;
        let px: Vec<[f32; 3]> = img.pixels().map(|p| [p.0[0] as f32 / 255.0, p.0[1] as f32 / 255.0, p.0[2] as f32 / 255.0]).collect();
        if n == res {
            return px;
        }
        // resample with a box filter (down) or bilinear taps (up)
        let mut out = vec![[0.0f32; 3]; res * res];
        let k = n as f32 / res as f32;
        let taps = (k.ceil() as usize).max(1);
        for y in 0..res {
            for x in 0..res {
                let mut acc = [0.0f32; 3];
                for ty in 0..taps {
                    for tx in 0..taps {
                        let sx = (((x as f32 + (tx as f32 + 0.5) / taps as f32) * k) as usize).min(n - 1);
                        let sy = (((y as f32 + (ty as f32 + 0.5) / taps as f32) * k) as usize).min(n - 1);
                        for c in 0..3 {
                            acc[c] += px[sy * n + sx][c];
                        }
                    }
                }
                let inv = 1.0 / (taps * taps) as f32;
                out[y * res + x] = [acc[0] * inv, acc[1] * inv, acc[2] * inv];
            }
        }
        out
    };
    let (col, nrm, hao) = (load(src[0]), load(src[1]), load(src[2]));
    let to_lin = |v: f32| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) };
    let enc = |x: f32| -> u8 {
        let x = saturate(x);
        let v = if x <= 0.0031308 { x * 12.92 } else { 1.055 * x.powf(1.0 / 2.4) - 0.055 };
        (v * 255.0 + 0.5) as u8
    };
    // average colour of the procedural layer, and of the photograph
    let proc = gen_layer(id, 128);
    let mut target = [0.0f32; 3];
    for c in &proc.c {
        for k in 0..3 {
            target[k] += c[k];
        }
    }
    let mut mean = [0.0f32; 3];
    let lin: Vec<[f32; 3]> = col.iter().map(|c| [to_lin(c[0]), to_lin(c[1]), to_lin(c[2])]).collect();
    for c in &lin {
        for k in 0..3 {
            mean[k] += c[k];
        }
    }
    let mut gain = [1.0f32; 3];
    for k in 0..3 {
        gain[k] = (target[k] / proc.c.len() as f32) / (mean[k] / lin.len() as f32).max(1e-4);
    }
    // birch keeps its drawn white-and-black pattern; the photograph only adds the surface
    // paint keeps its even drawn base (the colour comes from the model) and takes only the wear
    let detail_only = if id == L_BARK_BIRCH || id == L_PAINT { Some(gen_layer(id, res)) } else { None };
    // layers with no drawn predecessor keep the photograph as it is
    if id == L_STONE || id == L_DRYWALL || id == L_TREAD || id == L_LEATHER || id >= L_ASPHALT {
        gain = [1.0; 3];
    }
    // keep some of the photograph's own hue: pull the gains part of the way to their average
    let g_avg = (gain[0] + gain[1] + gain[2]) / 3.0;
    for g in gain.iter_mut() {
        *g = lerp(*g, g_avg, 0.35);
    }
    let mut albedo = vec![0u8; res * res * 4];
    let mut normal = vec![0u8; res * res * 4];
    for i in 0..res * res {
        for k in 0..3 {
            albedo[i * 4 + k] = match &detail_only {
                Some(d) => {
                    let l = (lin[i][0] + lin[i][1] + lin[i][2]) / ((mean[0] + mean[1] + mean[2]) / lin.len() as f32).max(1e-4);
                    enc(d.c[i][k] * lerp(1.0, l.clamp(0.4, 1.6), if id == L_PAINT { 0.28 } else { 0.6 }))
                }
                None => enc(lin[i][k] * gain[k]),
            };
        }
        albedo[i * 4 + 3] = (saturate(hao[i][0]) * 255.0 + 0.5) as u8;
        normal[i * 4] = (nrm[i][0] * 255.0 + 0.5) as u8;
        normal[i * 4 + 1] = (nrm[i][1] * 255.0 + 0.5) as u8;
        // old paint still has some gloss left
        let ro = if id == L_PAINT { nrm[i][2] * 0.5 + 0.12 } else { nrm[i][2] };
        normal[i * 4 + 2] = (saturate(ro) * 255.0 + 0.5) as u8;
        normal[i * 4 + 3] = (saturate(0.25 + 0.75 * hao[i][1]) * 255.0 + 0.5) as u8;
    }
    (mip_chain(albedo, res, false, true), mip_chain(normal, res, false, false))
}

/// A scanned material: the photographs are used as they are.
fn scan_layer(i: usize, res: usize) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let (_, cutout, col, nrm, occ) = crate::scan_gen::MATS[i];
    let fit = |img: image::DynamicImage| -> image::RgbaImage {
        if img.width() as usize == res {
            img.to_rgba8()
        } else {
            img.resize_exact(res as u32, res as u32, image::imageops::FilterType::Triangle).to_rgba8()
        }
    };
    let c = fit(image::load_from_memory(col).expect("scan colour"));
    let n = fit(image::load_from_memory(nrm).expect("scan normal"));
    let o = fit(image::load_from_memory(occ).expect("scan occlusion"));
    let mut albedo = vec![0u8; res * res * 4];
    let mut normal = vec![0u8; res * res * 4];
    for (i, ((c, n), o)) in c.pixels().zip(n.pixels()).zip(o.pixels()).enumerate() {
        albedo[i * 4..i * 4 + 3].copy_from_slice(&c.0[..3]);
        albedo[i * 4 + 3] = if cutout { c.0[3] } else { 128 };
        normal[i * 4] = n.0[0];
        normal[i * 4 + 1] = n.0[1];
        normal[i * 4 + 2] = n.0[2];
        normal[i * 4 + 3] = (63.75 + 0.75 * o.0[0] as f32) as u8;
    }
    (mip_chain(albedo, res, cutout, true), mip_chain(normal, res, false, false))
}

impl Materials {
    pub fn generate(res: usize) -> Materials {
        let t0 = std::time::Instant::now();
        // DIRT_DBG containing 'p' falls back to the fully procedural textures
        let no_photo = std::env::var("DIRT_DBG").map_or(false, |v| v.contains('p'));
        let next = AtomicUsize::new(0);
        let out: Mutex<Vec<Option<(Vec<Vec<u8>>, Vec<Vec<u8>>)>>> = Mutex::new((0..L_COUNT).map(|_| None).collect());
        let threads = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(4).min(L_COUNT);
        std::thread::scope(|s| {
            for _ in 0..threads {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= L_COUNT {
                        break;
                    }
                    if i >= L_BUILTIN {
                        let r = scan_layer(i - L_BUILTIN, res);
                        out.lock().unwrap()[i] = Some(r);
                        continue;
                    }
                    let r = match (photo_source(i as u8), foliage_source(i as u8)) {
                        (Some(src), _) if !no_photo => photo_layer(i as u8, res, src),
                        (_, Some(png)) if !no_photo => foliage_layer(i as u8, res, png),
                        _ => gen_layer(i as u8, res).finish(),
                    };
                    out.lock().unwrap()[i] = Some(r);
                });
            }
        });
        let mut albedo = Vec::new();
        let mut normal = Vec::new();
        for o in out.into_inner().unwrap() {
            let (a, n) = o.unwrap();
            albedo.push(a);
            normal.push(n);
        }
        eprintln!("materials: {} layers at {}px in {:.2}s", L_COUNT, res, t0.elapsed().as_secs_f32());
        Materials { res, layers: L_COUNT, albedo, normal }
    }
}

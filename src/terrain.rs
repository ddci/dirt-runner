//! Runtime terrain: static world maps + a high resolution deformation layer the wheels dig into.
use crate::util::*;
use crate::world::*;
use glam::{Vec2, Vec3};

/// Deformation grid resolution over the whole world (4.9 cm texels).
pub const DEF: usize = 8192;
/// Metres represented by i16::MAX in the deformation map.
pub const DEF_SCALE: f32 = 3.2767;
const DEF_UNIT: f32 = DEF_SCALE / 32767.0;

#[derive(Clone, Copy, Default, Debug)]
pub struct Surface {
    pub dirt: f32,
    pub mud: f32,
    pub rock: f32,
    pub forest: f32,
    pub grass: f32,
    pub wet: f32,
    /// How deep the ground may be pushed below its original level here (m).
    pub max_sink: f32,
    /// Current depth below original level (m, positive = sunk).
    pub sunk: f32,
    /// True when resting on a rigid overlay (bridge, log, rock).
    pub rigid: bool,
}

impl Surface {
    /// 0 = rigid, 1 = deep soft mud.
    pub fn softness(&self) -> f32 {
        if self.rigid {
            return 0.0;
        }
        // Firm bottom is reached when the mud layer is used up.
        let left = saturate((self.max_sink - self.sunk) / 0.12);
        saturate(self.mud * 1.1 + self.grass * 0.1 * self.wet) * left
    }
    /// Peak friction coefficient.
    pub fn mu(&self) -> f32 {
        if self.rigid {
            return 0.8;
        }
        let base = self.dirt * 0.88 + self.rock * 0.92 + self.forest * 0.72 + self.grass * 0.74;
        let rest = (1.0 - self.dirt - self.rock - self.forest - self.grass - self.mud).max(0.0);
        let hard = base + rest * 0.72;
        // Mud: slimy on top, a bit better once the wheel has cut down to the firm layer.
        let bottom = 1.0 - saturate((self.max_sink - self.sunk) / 0.1);
        let mud_mu = lerp(0.36, 0.56, bottom);
        let mu = hard + self.mud * mud_mu;
        mu * (1.0 - 0.16 * self.wet * (1.0 - self.mud))
    }
}

pub struct Terrain {
    pub world: World,
    pub deform: Vec<i16>,
    /// Dirty texel rectangle (x0, y0, x1, y1) inclusive, to upload to the GPU.
    pub dirty: Option<(usize, usize, usize, usize)>,
    /// loose solid things lying near the truck (capsules: end, end, radius) that wheels ride over
    pub dyn_obst: Vec<(Vec3, Vec3, f32)>,
    /// trunks of felled trees, lying where they fell
    pub fallen: Vec<(Vec3, Vec3, f32)>,
}

#[inline]
fn def_coord(x: f32) -> f32 {
    ((x + HALF) / WORLD * DEF as f32 - 0.5).clamp(0.0, DEF as f32 - 1.001)
}

impl Terrain {
    pub fn new(world: World) -> Terrain {
        let mut t = Terrain { world, deform: vec![0i16; DEF * DEF], dirty: None, dyn_obst: Vec::new(), fallen: Vec::new() };
        if !std::env::var("DIRT_DBG").map(|v| v.contains('r')).unwrap_or(false) {
            t.prestamp_tracks();
        }
        // the holes in the town's asphalt are real holes
        crate::town::stamp(&t.world.town, &mut t.deform, DEF, DEF_UNIT);
        t.dirty = Some((0, 0, DEF - 1, DEF - 1));
        t
    }

    /// The roads have been driven for years: cut the old wheel ruts, their shoulders and the lumpy surface of
    /// the mud holes into the fine deformation layer, so they are real relief and not a texture.
    fn prestamp_tracks(&mut self) {
        let t0 = std::time::Instant::now();
        let texel = WORLD / DEF as f32;
        let step = 0.03f32;
        const GAUGE: f32 = 1.02;
        let nroads = self.world.roads.len();
        for ri in 0..nroads {
            let total = self.world.roads[ri].path.length();
            let half_w = self.world.roads[ri].half_width;
            let overgrown = self.world.roads[ri].overgrown;
            let seed = 300 + ri as u32 * 17;
            let n = (total / step) as usize;
            for k in 0..n {
                let s = k as f32 * step;
                let (p, a, b) = {
                    let path = &self.world.roads[ri].path;
                    (path.at(s).0, path.at(s - 0.6).0, path.at(s + 0.6).0)
                };
                let tan = (b - a).normalize_or_zero();
                if tan == Vec2::ZERO {
                    continue;
                }
                let nrm = Vec2::new(-tan.y, tan.x);
                // nothing on bridges or slabs, and the river washes its ford smooth
                if self.world.overlay_height(p.x, p.y).is_some() {
                    continue;
                }
                let wd = self.world.water_level(p.x, p.y) - self.world.base_h(p.x, p.y);
                let ford = 1.0 - smoothstep(0.1, 0.35, wd);
                if ford <= 0.0 {
                    continue;
                }
                // three generations of tracks: the line everyone drives, an older one beside it, and a stray
                let mut pass = [(0.0f32, 0.0f32, 0.0f32, 0.0f32); 3]; // centre offset, depth left, depth right, presence
                for (q, ps) in pass.iter_mut().enumerate() {
                    let qf = q as f32;
                    let amp = [0.10, 0.34, 0.62][q];
                    let c = amp * 2.0 * fbm2(s / [23.0, 31.0, 17.0][q], qf * 7.3 + 1.0, 2, seed + q as u32, 0);
                    let pres = match q {
                        0 => 0.45 + 0.55 * smoothstep(-0.2, 0.1, fbm2(s / 14.0, 2.0, 2, seed + 4, 0)),
                        1 => smoothstep(-0.12, 0.12, fbm2(s / 26.0, 4.0, 2, seed + 5, 0)),
                        _ => smoothstep(0.05, 0.25, fbm2(s / 19.0, 9.0, 2, seed + 6, 0)),
                    };
                    let dl = 0.55 + 0.9 * (fbm2(s / 8.0, qf * 3.0, 2, seed + 8, 0) * 0.5 + 0.5);
                    let dr = 0.55 + 0.9 * (fbm2(s / 8.0, qf * 3.0 + 40.0, 2, seed + 9, 0) * 0.5 + 0.5);
                    let age = [1.0, 0.62, 0.5][q];
                    *ps = (c, dl * age, dr * age, pres);
                }
                let w_max = half_w + 1.3;
                let nb = (w_max / step) as i32;
                for bi in -nb..=nb {
                    let lat = bi as f32 * step;
                    let x = p.x + nrm.x * lat;
                    let z = p.y + nrm.y * lat;
                    let fi = (x + HALF) / texel;
                    let fj = (z + HALF) / texel;
                    if fi < 2.0 || fj < 2.0 || fi > DEF as f32 - 3.0 || fj > DEF as f32 - 3.0 {
                        continue;
                    }
                    let (i, j) = (fi as usize, fj as usize);
                    let sp = self.world.splat_at(x, z);
                    let mud = sp[1];
                    let roadness = smoothstep(0.25, 0.6, sp[0] + mud);
                    if roadness <= 0.0 {
                        continue;
                    }
                    let soft_lim = mud * self.world.mud_depth_at(x, z).max(0.05);
                    let mudk = smoothstep(0.2, 0.55, mud);
                    let mut cut = 0.0f32;
                    let mut berm = 0.0f32;
                    let mut print = 0.0f32;
                    // nobody drives a ruler-straight line: the walls of a rut are ragged and its floor uneven
                    let rag = gnoise2(x * 2.3, z * 2.3, 905, 0) * 0.055 + gnoise2(x * 7.1, z * 7.1, 906, 0) * 0.02;
                    let floor_n = 0.78 + 0.5 * gnoise2(x * 1.3, z * 1.3, 907, 0);
                    for (q, &(c, dl, dr, pres)) in pass.iter().enumerate() {
                        if pres <= 0.0 {
                            continue;
                        }
                        for side in [-1.0f32, 1.0] {
                            let au = ((lat - (c + side * GAUGE)).abs() + rag).max(0.0);
                            if au > 0.66 {
                                continue;
                            }
                            let dk = if side < 0.0 { dl } else { dr };
                            // packed earth takes a shallow print, mud a deep trough
                            let depth = lerp(lerp(0.022, 0.034, overgrown), (0.075f32).min(soft_lim * 0.45).max(0.03), mudk) * dk * pres * floor_n;
                            let wall = 1.0 - smoothstep(lerp(0.13, 0.08, mudk), lerp(0.25, 0.33, mudk), au);
                            cut = cut.min(-depth * wall);
                            let ridge = smoothstep(0.2, 0.3, au) * (1.0 - smoothstep(0.3, 0.6, au));
                            berm = berm.max(ridge * depth * 0.55);
                            if q == 0 && au < 0.2 {
                                let u = (s + au * 0.85) / 0.26;
                                if u.rem_euclid(1.0) < 0.42 {
                                    print = 0.011 * mudk * pres;
                                }
                            }
                        }
                    }
                    // clods and footprints: churned mud is never flat
                    let lump = (gnoise2(x * 3.3, z * 3.3, 911, 0).abs() * 0.6 + gnoise2(x * 8.9, z * 8.9, 912, 0).abs() * 0.4 - 0.2) * 0.085 * mudk;
                    let free = saturate(1.0 + cut / 0.012);
                    // at and below the water table the mud is smooth silt: no clods to poke through the surface
                    let dry = 1.0 - smoothstep(-0.09, -0.015, self.world.water_level(x, z) - self.world.base_h(x, z));
                    let mut h = cut - print * dry + (berm * free * mudk + lump * (0.35 + 0.65 * free)) * dry;
                    // raised ground is drawn as mud, so on packed dirt nothing rises
                    if mudk < 0.5 {
                        h = h.min(0.003 * mudk);
                    }
                    h *= roadness * ford;
                    let v = (h / DEF_UNIT).round() as i16;
                    let idx = j * DEF + i;
                    let cur = self.deform[idx];
                    self.deform[idx] = if cur == 0 { v } else { cur.min(v) };
                }
            }
        }
        self.dirty = Some((0, 0, DEF - 1, DEF - 1));
        eprintln!("terrain: old tracks cut in {:.2}s", t0.elapsed().as_secs_f32());
    }

    #[inline]
    pub fn deform_at(&self, x: f32, z: f32) -> f32 {
        let fx = def_coord(x);
        let fz = def_coord(z);
        let (i, j) = (fx as usize, fz as usize);
        let (u, v) = (fx - i as f32, fz - j as f32);
        let a = self.deform[j * DEF + i] as f32;
        let b = self.deform[j * DEF + i + 1] as f32;
        let c = self.deform[(j + 1) * DEF + i] as f32;
        let d = self.deform[(j + 1) * DEF + i + 1] as f32;
        lerp(lerp(a, b, u), lerp(c, d, u), v) * DEF_UNIT
    }

    /// Soil surface height (base + deformation).
    #[inline]
    pub fn ground(&self, x: f32, z: f32) -> f32 {
        self.world.base_h(x, z) + self.deform_at(x, z)
    }

    /// Height of whatever a wheel would touch (soil or rigid overlay). Second value: rigid?
    #[inline]
    pub fn solid(&self, x: f32, z: f32) -> (f32, bool) {
        let g = self.ground(x, z);
        match self.world.overlay_height(x, z) {
            Some(o) if o > g => (o, true),
            _ => (g, false),
        }
    }

    /// What a wheel rests on: the ground, a fixed overlay, or a loose log or bench lying in the way.
    #[inline]
    pub fn support(&self, x: f32, z: f32) -> (f32, bool) {
        let g = self.ground(x, z);
        let (mut h, mut rigid) = match self.world.overlay_height(x, z) {
            Some(o) if o > g => (o, true),
            _ => (g, false),
        };
        for (a, b, r) in self.dyn_obst.iter().chain(self.fallen.iter()) {
            // quick reject, then the top of the capsule over this point
            if x < a.x.min(b.x) - r || x > a.x.max(b.x) + r || z < a.z.min(b.z) - r || z > a.z.max(b.z) + r {
                continue;
            }
            let (dx, dz) = (b.x - a.x, b.z - a.z);
            let l2 = dx * dx + dz * dz;
            let t = if l2 > 1e-6 { (((x - a.x) * dx + (z - a.z) * dz) / l2).clamp(0.0, 1.0) } else { 0.5 };
            let (px, pz) = (a.x + dx * t, a.z + dz * t);
            let d2 = (x - px).powi(2) + (z - pz).powi(2);
            if d2 < r * r {
                let top = a.y + (b.y - a.y) * t + (r * r - d2).sqrt();
                // only things actually lying on the ground count, not what is falling past
                if top > h && top < g + 0.6 {
                    h = top;
                    rigid = true;
                }
            }
        }
        (h, rigid)
    }

    pub fn normal(&self, x: f32, z: f32, e: f32) -> Vec3 {
        let hx = self.solid(x + e, z).0 - self.solid(x - e, z).0;
        let hz = self.solid(x, z + e).0 - self.solid(x, z - e).0;
        Vec3::new(-hx, 2.0 * e, -hz).normalize()
    }

    /// Water surface height at a point, if there is water above the ground there.
    pub fn water(&self, x: f32, z: f32) -> Option<f32> {
        let w = self.world.water_level(x, z);
        if w > self.ground(x, z) + 0.004 {
            Some(w)
        } else {
            None
        }
    }

    pub fn surface(&self, x: f32, z: f32) -> Surface {
        let s = self.world.splat_at(x, z);
        let a = self.world.aux_at(x, z);
        let (g, rigid) = {
            let g = self.ground(x, z);
            match self.world.overlay_height(x, z) {
                Some(o) if o > g => (o, true),
                _ => (g, false),
            }
        };
        let _ = g;
        let grass = (1.0 - s[0] - s[1] - s[2] - s[3]).max(0.0);
        let wet = (a[0] + self.world.rain_wet * 0.8).min(1.0);
        let md = self.world.mud_depth_at(x, z);
        let max_sink = s[1] * md.max(0.05) + grass * lerp(0.03, 0.06, wet) + s[3] * 0.03 + s[0] * lerp(0.012, 0.04, wet);
        Surface { dirt: s[0], mud: s[1], rock: s[2], forest: s[3], grass, wet, max_sink, sunk: -self.deform_at(x, z), rigid }
    }

    fn mark_dirty(&mut self, i0: usize, j0: usize, i1: usize, j1: usize) {
        self.dirty = Some(match self.dirty {
            None => (i0, j0, i1, j1),
            Some((a, b, c, d)) => (a.min(i0), b.min(j0), c.max(i1), d.max(j1)),
        });
    }

    /// Press a tyre into the ground. `hub` is the wheel centre, `fwd` its rolling direction (unit, xz),
    /// `push` how far below its current resting position the tyre surface should cut this call,
    /// `roll` the rolled distance of the tyre surface (for tread prints).
    /// Returns the average depth actually removed (m), used for particle amounts.
    pub fn stamp_wheel(&mut self, hub: Vec3, fwd: Vec2, radius: f32, width: f32, push: f32, roll: f32, tread: f32, plow_dir: f32) -> f32 {
        let texel = WORLD / DEF as f32;
        let side = Vec2::new(-fwd.y, fwd.x);
        let reach_a = radius * 0.72;
        let reach_b = width * 0.5 + 0.28;
        let ext = reach_a.max(reach_b) + texel * 2.0;
        let ci = (hub.x + HALF) / texel;
        let cj = (hub.z + HALF) / texel;
        let r = (ext / texel).ceil() as i32;
        let i0 = (ci as i32 - r).clamp(1, DEF as i32 - 2) as usize;
        let i1 = (ci as i32 + r).clamp(1, DEF as i32 - 2) as usize;
        let j0 = (cj as i32 - r).clamp(1, DEF as i32 - 2) as usize;
        let j1 = (cj as i32 + r).clamp(1, DEF as i32 - 2) as usize;
        if i0 >= i1 || j0 >= j1 {
            return 0.0;
        }
        let hw = width * 0.5;
        let mut removed = 0.0f32;
        let mut count = 0u32;
        // Soil properties are sampled once at the centre and at a few points (cheap, smooth enough).
        let surf_c = self.surface(hub.x, hub.z);
        if surf_c.rigid {
            return 0.0;
        }
        let pitch = 0.26;
        let plow = 0.82 * surf_c.softness();
        for j in j0..=j1 {
            for i in i0..=i1 {
                let x = (i as f32 + 0.5) * texel - HALF;
                let z = (j as f32 + 0.5) * texel - HALF;
                let d = Vec2::new(x - hub.x, z - hub.z);
                let a = d.dot(fwd);
                let b = d.dot(side);
                if a.abs() > reach_a || b.abs() > hw + 0.02 {
                    continue;
                }
                // tyre cross-section: flat tread with rounded shoulders
                let sh = ((b.abs() - (hw - 0.07)).max(0.0) / 0.09).min(1.0);
                let shoulder = sh * sh * 0.05;
                // chevron lugs
                let u = (roll + a + b.abs() * 0.85) / pitch;
                let lug = if u.rem_euclid(1.0) < 0.42 { 1.0 } else { 0.0 };
                // soft soil ahead of a moving wheel is bulldozed: the leading wall is cut to a shallow ramp
                let mut prof = radius - (radius * radius - a * a).sqrt();
                let ahead = a * plow_dir > 0.0;
                if ahead {
                    prof *= 1.0 - plow;
                }
                let bottom = hub.y - radius + prof + shoulder - push - lug * tread * (1.0 - sh);
                let base = self.world.base_h(x, z);
                let idx = j * DEF + i;
                let cur = self.deform[idx] as f32 * DEF_UNIT;
                let target = bottom - base;
                if target < cur {
                    // local limit: interpolate limit from centre surface (mud depth varies slowly)
                    let lim = -surf_c.max_sink;
                    let mut nd = target.max(lim).min(cur);
                    if ahead {
                        nd = nd.max(cur - 0.022);
                    }
                    if nd < cur {
                        removed += cur - nd;
                        self.deform[idx] = (nd / DEF_UNIT).round().clamp(-32767.0, 32767.0) as i16;
                    }
                }
                count += 1;
            }
        }
        if count == 0 {
            return 0.0;
        }
        let avg = removed / count as f32;
        // Displaced soil piles up beside the tyre as a berm.
        if avg > 0.0004 && surf_c.mud > 0.2 {
            let amount = avg * 1.6 * surf_c.mud;
            for j in j0..=j1 {
                for i in i0..=i1 {
                    let x = (i as f32 + 0.5) * texel - HALF;
                    let z = (j as f32 + 0.5) * texel - HALF;
                    let d = Vec2::new(x - hub.x, z - hub.z);
                    let a = d.dot(fwd);
                    let b = d.dot(side).abs();
                    if a.abs() > reach_a * 0.8 || b <= hw + 0.02 || b > reach_b {
                        continue;
                    }
                    let t = (b - hw) / (reach_b - hw);
                    let n = h01(hash2i(i as i32, j as i32, 7)) * 0.7 + 0.5;
                    let k = (1.0 - t) * (1.0 - t) * n * (1.0 - (a.abs() / (reach_a * 0.8)).powi(2));
                    let idx = j * DEF + i;
                    let cur = self.deform[idx] as f32 * DEF_UNIT;
                    // berms only grow up to a limit relative to the original surface
                    let nd = (cur + amount * k).min(cur.max(0.11 * surf_c.mud * n));
                    self.deform[idx] = (nd / DEF_UNIT).round().clamp(-32767.0, 32767.0) as i16;
                }
            }
        }
        self.mark_dirty(i0, j0, i1, j1);
        avg
    }

    /// Wet mud cannot hold a steep face: wherever neighbouring texels differ by more than the angle of
    /// repose, soil slides from the high one to the low one. Volume is conserved.
    pub fn slump(&mut self, x: f32, z: f32, radius: f32, strength: f32) {
        let texel = WORLD / DEF as f32;
        let r = (radius / texel).ceil() as i32;
        let ci = ((x + HALF) / texel) as i32;
        let cj = ((z + HALF) / texel) as i32;
        let i0 = (ci - r).clamp(1, DEF as i32 - 3) as usize;
        let i1 = (ci + r).clamp(1, DEF as i32 - 3) as usize;
        let j0 = (cj - r).clamp(1, DEF as i32 - 3) as usize;
        let j1 = (cj + r).clamp(1, DEF as i32 - 3) as usize;
        if i0 >= i1 || j0 >= j1 {
            return;
        }
        // steepest stable step between two texels (about 40 degrees)
        let limit = (0.85 * texel / DEF_UNIT) as i32;
        let rate = (0.3 * strength).min(0.45);
        let mut moved = false;
        for j in j0..=j1 {
            for i in i0..=i1 {
                if (i as i32 - ci).pow(2) + (j as i32 - cj).pow(2) > r * r {
                    continue;
                }
                let idx = j * DEF + i;
                for n in [idx + 1, idx + DEF] {
                    let d = self.deform[idx] as i32 - self.deform[n] as i32;
                    if d.abs() > limit {
                        let mv = (((d.abs() - limit) as f32) * rate) as i32 * d.signum();
                        if mv != 0 {
                            self.deform[idx] = (self.deform[idx] as i32 - mv).clamp(-32767, 32767) as i16;
                            self.deform[n] = (self.deform[n] as i32 + mv).clamp(-32767, 32767) as i16;
                            moved = true;
                        }
                    }
                }
            }
        }
        if moved {
            self.mark_dirty(i0, j0, i1 + 1, j1 + 1);
        }
    }

    /// A lump of mud lands and stays where it fell.
    pub fn blob(&mut self, x: f32, z: f32, radius: f32, height: f32) {
        let texel = WORLD / DEF as f32;
        let r = (radius / texel).ceil() as i32 + 1;
        let fx = (x + HALF) / texel - 0.5;
        let fz = (z + HALF) / texel - 0.5;
        let (ci, cj) = (fx.round() as i32, fz.round() as i32);
        if ci - r < 1 || cj - r < 1 || ci + r > DEF as i32 - 2 || cj + r > DEF as i32 - 2 {
            return;
        }
        if self.world.overlay_height(x, z).is_some() {
            return;
        }
        let rr = radius / texel;
        // lumps pile up only so far above the untouched ground
        let cap: f32 = 0.075;
        for j in cj - r..=cj + r {
            for i in ci - r..=ci + r {
                let d = ((i as f32 - fx).powi(2) + (j as f32 - fz).powi(2)).sqrt() / rr;
                if d >= 1.0 {
                    continue;
                }
                let idx = j as usize * DEF + i as usize;
                let cur = self.deform[idx] as f32 * DEF_UNIT;
                let nd = (cur + height * (1.0 - d * d)).min(cap.max(cur));
                self.deform[idx] = (nd / DEF_UNIT).round().clamp(-32767.0, 32767.0) as i16;
            }
        }
        self.mark_dirty((ci - r) as usize, (cj - r) as usize, (ci + r) as usize, (cj + r) as usize);
    }

    /// Generic round dent (used for chassis bellying into mud and for pre-made tracks).
    pub fn dent(&mut self, x: f32, z: f32, radius: f32, floor_y: f32) {
        let texel = WORLD / DEF as f32;
        let r = (radius / texel).ceil() as i32;
        let ci = ((x + HALF) / texel) as i32;
        let cj = ((z + HALF) / texel) as i32;
        let i0 = (ci - r).clamp(1, DEF as i32 - 2) as usize;
        let i1 = (ci + r).clamp(1, DEF as i32 - 2) as usize;
        let j0 = (cj - r).clamp(1, DEF as i32 - 2) as usize;
        let j1 = (cj + r).clamp(1, DEF as i32 - 2) as usize;
        if i0 >= i1 || j0 >= j1 {
            return;
        }
        let s = self.surface(x, z);
        if s.rigid || s.max_sink < 0.02 {
            return;
        }
        for j in j0..=j1 {
            for i in i0..=i1 {
                let px = (i as f32 + 0.5) * texel - HALF;
                let pz = (j as f32 + 0.5) * texel - HALF;
                let d = ((px - x).powi(2) + (pz - z).powi(2)).sqrt() / radius;
                if d >= 1.0 {
                    continue;
                }
                let base = self.world.base_h(px, pz);
                let target = (floor_y + d * d * 0.08 - base).max(-s.max_sink);
                let idx = j * DEF + i;
                let cur = self.deform[idx] as f32 * DEF_UNIT;
                if target < cur {
                    self.deform[idx] = (target / DEF_UNIT).round().clamp(-32767.0, 32767.0) as i16;
                }
            }
        }
        self.mark_dirty(i0, j0, i1, j1);
    }
}

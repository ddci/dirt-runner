//! Interactive water surface: a small wave simulation that follows the truck. Wheels, the hull,
//! floating debris and falling spray disturb it; churned-up silt clouds the water for a while.
//!
//! The grid is addressed toroidally by world cell, so moving the window never copies anything:
//! cells that scroll out are simply cleared as they come back in on the other side.
use crate::util::*;

/// Cells per side.
pub const RN: usize = 256;
/// Cell size in metres (the window is RN * RCELL = 32 m across).
pub const RCELL: f32 = 0.125;
const STEP: f32 = 1.0 / 60.0;
/// Wave speed (m/s): about right for water a hand deep.
const SPEED: f32 = 2.1;
const MASK: i32 = RN as i32 - 1;

pub struct Ripple {
    h: Vec<f32>,
    v: Vec<f32>,
    turb: Vec<f32>,
    /// world cell of the window's corner
    ox: i32,
    oz: i32,
    acc: f32,
    started: bool,
    /// (height, turbidity) per cell in storage order, ready for upload
    pub out: Vec<[f32; 2]>,
    /// set when the surface is not flat (skip the upload otherwise)
    pub active: bool,
    /// `out` changed since the last upload
    pub upload: bool,
    quiet: u32,
}

impl Ripple {
    pub fn new() -> Ripple {
        Ripple { h: vec![0.0; RN * RN], v: vec![0.0; RN * RN], turb: vec![0.0; RN * RN], ox: 0, oz: 0, acc: 0.0, started: false, out: vec![[0.0; 2]; RN * RN], active: true, upload: true, quiet: 0 }
    }

    #[inline]
    fn idx(ci: i32, cj: i32) -> usize {
        ((cj & MASK) as usize) * RN + (ci & MASK) as usize
    }

    /// Keep the window centred on (x, z).
    pub fn recenter(&mut self, x: f32, z: f32) {
        let nx = (x / RCELL).floor() as i32 - RN as i32 / 2;
        let nz = (z / RCELL).floor() as i32 - RN as i32 / 2;
        if !self.started {
            self.started = true;
            self.ox = nx;
            self.oz = nz;
            return;
        }
        let (dx, dz) = (nx - self.ox, nz - self.oz);
        if dx == 0 && dz == 0 {
            return;
        }
        if dx.abs() >= RN as i32 || dz.abs() >= RN as i32 {
            self.h.fill(0.0);
            self.v.fill(0.0);
            self.turb.fill(0.0);
        } else {
            // columns / rows of world cells that have just entered the window
            let cols = if dx > 0 { self.ox + RN as i32..nx + RN as i32 } else { nx..self.ox };
            for ci in cols {
                for cj in 0..RN as i32 {
                    let k = Self::idx(ci, cj);
                    self.h[k] = 0.0;
                    self.v[k] = 0.0;
                    self.turb[k] = 0.0;
                }
            }
            let rows = if dz > 0 { self.oz + RN as i32..nz + RN as i32 } else { nz..self.oz };
            for cj in rows {
                for ci in 0..RN as i32 {
                    let k = Self::idx(ci, cj);
                    self.h[k] = 0.0;
                    self.v[k] = 0.0;
                    self.turb[k] = 0.0;
                }
            }
        }
        self.ox = nx;
        self.oz = nz;
    }

    fn splat(&mut self, x: f32, z: f32, radius: f32, mut f: impl FnMut(&mut Ripple, usize, f32)) {
        let r = (radius / RCELL).ceil() as i32 + 1;
        let (cx, cz) = (x / RCELL - 0.5, z / RCELL - 0.5);
        let (ci0, cj0) = (cx.round() as i32, cz.round() as i32);
        // ignore anything outside the window (it would wrap around)
        if ci0 - r < self.ox || ci0 + r >= self.ox + RN as i32 || cj0 - r < self.oz || cj0 + r >= self.oz + RN as i32 {
            return;
        }
        let rr = radius / RCELL;
        for cj in cj0 - r..=cj0 + r {
            for ci in ci0 - r..=ci0 + r {
                let d = ((ci as f32 - cx).powi(2) + (cj as f32 - cz).powi(2)).sqrt() / rr;
                if d < 1.0 {
                    let w = (1.0 - d * d).powi(2);
                    f(self, Self::idx(ci, cj), w);
                }
            }
        }
    }

    /// Push the surface up (+) or down (-): `amount` is a velocity impulse in metres per step.
    pub fn disturb(&mut self, x: f32, z: f32, radius: f32, amount: f32) {
        self.splat(x, z, radius, |s, k, w| s.v[k] += amount * w);
        self.quiet = 0;
        self.active = true;
    }

    /// Cloud the water with silt.
    pub fn stir(&mut self, x: f32, z: f32, radius: f32, amount: f32) {
        self.splat(x, z, radius, |s, k, w| s.turb[k] = (s.turb[k] + amount * w).min(1.0));
        self.quiet = 0;
        self.active = true;
    }

    /// Largest wave height in the window (for telemetry and sound).
    pub fn peak(&self) -> f32 {
        self.h.iter().fold(0.0f32, |a, b| a.max(b.abs()))
    }

    pub fn update(&mut self, dt: f32) {
        if !self.active {
            return;
        }
        self.acc = (self.acc + dt).min(STEP * 3.0);
        let k = (SPEED * STEP / RCELL).powi(2);
        while self.acc >= STEP {
            self.acc -= STEP;
            let n = RN;
            for j in 0..n {
                let (ju, jd) = ((j + n - 1) & (n - 1), (j + 1) & (n - 1));
                for i in 0..n {
                    let (il, ir) = ((i + n - 1) & (n - 1), (i + 1) & (n - 1));
                    let c = j * n + i;
                    let lap = self.h[j * n + il] + self.h[j * n + ir] + self.h[ju * n + i] + self.h[jd * n + i] - 4.0 * self.h[c];
                    self.v[c] = (self.v[c] + k * lap) * 0.9915;
                    self.out[c][0] = lap;
                }
            }
            let mut energy = 0.0f32;
            for c in 0..n * n {
                // a touch of viscosity keeps the surface from turning into grid noise
                let h = ((self.h[c] + self.v[c] + 0.04 * self.out[c][0]) * 0.9992).clamp(-0.22, 0.22);
                self.h[c] = h;
                energy = energy.max(h.abs()).max(self.v[c].abs() * 8.0);
                self.turb[c] *= 1.0 - STEP / 16.0;
            }
            // absorb at the window border so nothing wraps round
            const BAND: i32 = 10;
            for b in 0..BAND {
                let f = 0.80 + 0.2 * b as f32 / BAND as f32;
                for t in 0..RN as i32 {
                    for (ci, cj) in [(self.ox + b, self.oz + t), (self.ox + RN as i32 - 1 - b, self.oz + t), (self.ox + t, self.oz + b), (self.ox + t, self.oz + RN as i32 - 1 - b)] {
                        let c = Self::idx(ci, cj);
                        self.h[c] *= f;
                        self.v[c] *= f;
                    }
                }
            }
            if energy < 0.0006 {
                self.quiet += 1;
            } else {
                self.quiet = 0;
            }
        }
        // silt spreads a little
        if self.quiet < 600 {
            let n = RN;
            for j in 0..n {
                let (ju, jd) = ((j + n - 1) & (n - 1), (j + 1) & (n - 1));
                for i in 0..n {
                    let (il, ir) = ((i + n - 1) & (n - 1), (i + 1) & (n - 1));
                    let c = j * n + i;
                    let avg = (self.turb[j * n + il] + self.turb[j * n + ir] + self.turb[ju * n + i] + self.turb[jd * n + i]) * 0.25;
                    self.out[c] = [self.h[c], saturate(lerp(self.turb[c], avg, 0.5))];
                }
            }
            for c in 0..n * n {
                self.turb[c] = lerp(self.turb[c], self.out[c][1], (dt * 1.5).min(0.5));
            }
        }
        // a long-flat surface stops costing anything (the silt has long settled by then)
        if self.quiet > 1500 {
            self.h.fill(0.0);
            self.v.fill(0.0);
            self.turb.fill(0.0);
            self.out.fill([0.0; 2]);
            self.active = false;
        }
        self.upload = true;
    }
}

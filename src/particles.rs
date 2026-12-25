//! CPU particles: mud flung by the tyres, water spray, dust and exhaust smoke.
use crate::terrain::Terrain;
use crate::util::*;
use crate::vehicle::Vehicle;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Mud,
    /// a falling raindrop: a long faint streak
    Rain,
    /// a leaf coming down from a birch or an aspen
    Leaf,
    /// a proper lump of mud: heavy, bounces once, leaves a mark where it lands
    Clod,
    /// a torn sheet of wet mud coming off the tread: breaks up into strings and drops as it flies
    Sheet,
    Drop,
    Mist,
    Dust,
    Smoke,
}

#[derive(Clone, Copy)]
pub struct Particle {
    pub pos: Vec3,
    pub vel: Vec3,
    pub age: f32,
    pub life: f32,
    pub size: f32,
    pub kind: Kind,
    pub color: [f32; 3],
    pub seed: f32,
    /// how wet (glossy) the mud is, and whether a clod has bounced already
    pub wet: f32,
    pub bounced: bool,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct ParticleInst {
    pub pos_size: [f32; 4],
    pub vel_stretch: [f32; 4],
    pub color: [f32; 4],
    /// x = softness (0 = hard blob, 1 = soft puff), y = lit amount, z = seed, w = 0 or 1 + wetness for lumps of mud
    pub params: [f32; 4],
}

pub struct Particles {
    pub list: Vec<Particle>,
    rng: Rng,
    acc: [f32; 32],
    clod_acc: [f32; 8],
    haze_acc: [f32; 8],
    fling_acc: [f32; 8],
    sheet_acc: [f32; 8],
    squeeze_acc: [f32; 8],
    prev_sunk: [f32; 8],
    prev_water: [f32; 8],
    misc_acc: [f32; 4],
    /// where something fell into water this frame: position and a strength (for the wave simulation)
    pub water_hits: Vec<(Vec3, f32)>,
    /// clods that came to rest on the ground this frame: position and size
    pub ground_hits: Vec<(Vec3, f32)>,
}

const MAX: usize = 9000;

impl Particles {
    pub fn new() -> Particles {
        Particles { list: Vec::with_capacity(MAX), rng: Rng::new(99), acc: [0.0; 32], clod_acc: [0.0; 8], haze_acc: [0.0; 8], fling_acc: [0.0; 8], sheet_acc: [0.0; 8], squeeze_acc: [0.0; 8], prev_sunk: [0.0; 8], prev_water: [0.0; 8], misc_acc: [0.0; 4], water_hits: Vec::new(), ground_hits: Vec::new() }
    }

    fn spawn(&mut self, p: Particle) {
        if self.list.len() < MAX {
            self.list.push(p);
        }
    }

    pub fn emit_from_vehicle(&mut self, veh: &Vehicle, terrain: &Terrain, dt: f32) {
        let up = veh.up();
        let right = veh.right();
        for (i, w) in veh.wheels.iter().enumerate() {
            let hub = w.hub;
            let surf_speed = w.omega * crate::vehicle::sp().wheel_r;
            let dir_sign = if surf_speed >= 0.0 { 1.0 } else { -1.0 };
            let slip = w.slip.abs();
            let hub_vel = veh.vel + veh.ang.cross(hub - veh.pos);
            let speed = hub_vel.length();
            let out_side = if w.az < 0.0 { -right } else { right };
            if w.grounded && !w.surface.rigid {
                let s = &w.surface;
                let wetmud = s.mud * (0.5 + 0.5 * s.wet) + s.dirt * s.wet * 0.5 + (s.grass + s.forest) * s.wet * 0.25 * saturate(s.sunk * 30.0);
                // ---- mud chunks flung off the tread
                let rate = wetmud * (slip.min(10.0) * 64.0 + speed * 8.0) * saturate(w.load / 6000.0) * saturate(surf_speed.abs() / 1.0);
                self.acc[i] += rate * dt;
                while self.acc[i] >= 1.0 {
                    self.acc[i] -= 1.0;
                    // release point somewhere on the rear lower quadrant of the tyre
                    let phi = self.rng.range(0.55, 2.0);
                    let radial = -w.fwd * dir_sign * phi.sin() - up * phi.cos();
                    let tangent = -w.fwd * dir_sign * phi.cos() + up * phi.sin();
                    let pos = hub + radial * (crate::vehicle::sp().wheel_r + 0.02) + out_side * self.rng.sf() * 0.2;
                    let fling = surf_speed.abs() * self.rng.range(0.45, 1.0) + slip.min(4.0) * 0.3;
                    let vel = hub_vel * 0.6 + tangent * fling + out_side * self.rng.sf() * 0.9 * (1.0 + fling * 0.15) + self.rng.unit_vec() * 0.4;
                    let g = self.rng.range(0.7, 1.2);
                    let wet = s.wet;
                    let np = Particle { pos, vel, age: 0.0, life: self.rng.range(0.9, 2.2), size: (0.0035 + 0.02 * self.rng.f().powi(3)) * (1.0 + slip * 0.05).min(1.4), kind: Kind::Mud, color: [0.21 * g * (1.0 - wet * 0.25), 0.14 * g * (1.0 - wet * 0.25), 0.08 * g], seed: self.rng.f(), wet, bounced: false };
                    self.spawn(np);
                }
                // ---- sheets of mud peeled off the tread: the roost behind a driven wheel
                let rate = wetmud * (slip.min(8.0) * 2.2 + speed * 0.35) * saturate(w.load / 6000.0) * saturate((surf_speed.abs() - 1.0) / 2.5);
                self.sheet_acc[i] += rate * dt;
                while self.sheet_acc[i] >= 1.0 {
                    self.sheet_acc[i] -= 1.0;
                    let phi = self.rng.range(0.7, 1.9);
                    let radial = -w.fwd * dir_sign * phi.sin() - up * phi.cos();
                    let tangent = -w.fwd * dir_sign * phi.cos() + up * phi.sin();
                    let pos = hub + radial * (crate::vehicle::sp().wheel_r + 0.04) + out_side * self.rng.sf() * 0.14;
                    let fling = surf_speed.abs() * self.rng.range(0.5, 0.92) + slip.min(4.0) * 0.4;
                    let vel = hub_vel * 0.55 + tangent * fling + out_side * self.rng.sf() * 0.5 + self.rng.unit_vec() * 0.25;
                    let g = self.rng.range(0.75, 1.1);
                    let wet = s.wet.max(0.35);
                    let np = Particle { pos, vel, age: 0.0, life: self.rng.range(0.4, 0.8), size: self.rng.range(0.03, 0.065), kind: Kind::Sheet, color: [0.17 * g * (1.0 - wet * 0.25), 0.115 * g * (1.0 - wet * 0.25), 0.066 * g], seed: self.rng.f(), wet, bounced: false };
                    self.spawn(np);
                }
                // ---- mud squeezed out sideways from under the tyre as it sinks in: a slow bow wave of slop
                let deep = saturate(s.sunk * 9.0);
                let rate = wetmud * deep * (speed * 3.2 + slip.min(6.0) * 4.0) * saturate(w.load / 5000.0);
                self.squeeze_acc[i] += rate * dt;
                while self.squeeze_acc[i] >= 1.0 {
                    self.squeeze_acc[i] -= 1.0;
                    let side = if self.rng.chance(0.5) { 1.0 } else { -1.0 };
                    let lat = right * side;
                    let pos = w.contact + lat * (crate::vehicle::sp().wheel_w * 0.5 + 0.03) + w.fwd * self.rng.range(-0.25, 0.35) + Vec3::Y * 0.05;
                    let vel = hub_vel * 0.35 + lat * self.rng.range(0.9, 2.6) * (0.6 + speed * 0.12) + Vec3::Y * self.rng.range(0.7, 2.3) + self.rng.unit_vec() * 0.3;
                    let g = self.rng.range(0.75, 1.1);
                    let wet = s.wet.max(0.5);
                    let sheet = self.rng.chance(0.14);
                    let np = Particle { pos, vel, age: 0.0, life: self.rng.range(0.4, 0.8), size: if sheet { self.rng.range(0.04, 0.08) } else { 0.004 + 0.018 * self.rng.f().powi(2) }, kind: if sheet { Kind::Sheet } else { Kind::Mud }, color: [0.17 * g * (1.0 - wet * 0.25), 0.115 * g * (1.0 - wet * 0.25), 0.066 * g], seed: self.rng.f(), wet, bounced: false };
                    self.spawn(np);
                }
                // ---- dropping a wheel into soft mud throws it out to both sides at once
                let plunge = (s.sunk - self.prev_sunk[i]) / dt.max(1e-4);
                if plunge > 0.55 && wetmud > 0.3 && speed > 1.5 {
                    let n = ((plunge * 9.0) as usize).min(16);
                    for k in 0..n {
                        let lat = right * if k % 2 == 0 { 1.0 } else { -1.0 };
                        let pos = w.contact + lat * (crate::vehicle::sp().wheel_w * 0.5) + w.fwd * self.rng.sf() * 0.3 + Vec3::Y * 0.06;
                        let vel = hub_vel * 0.4 + lat * self.rng.range(1.5, 4.0) + Vec3::Y * self.rng.range(1.5, 3.8) + self.rng.unit_vec() * 0.5;
                        let g = self.rng.range(0.75, 1.1);
                        let (kind, size, life) = match k % 8 {
                            0 => (Kind::Sheet, self.rng.range(0.05, 0.11), self.rng.range(0.5, 0.9)),
                            1 => (Kind::Clod, self.rng.range(0.025, 0.05), 3.0),
                            _ => (Kind::Mud, 0.004 + 0.02 * self.rng.f().powi(2), self.rng.range(0.8, 1.6)),
                        };
                        let np = Particle { pos, vel, age: 0.0, life, size, kind, color: [0.17 * g, 0.115 * g, 0.066 * g], seed: self.rng.f(), wet: s.wet.max(0.5), bounced: false };
                        self.spawn(np);
                    }
                }
                // ---- clods: torn out of the rut by a slipping tyre
                let rate = wetmud * (slip.min(9.0) * 7.0 + speed * 0.8) * saturate(w.load / 6000.0) * saturate(surf_speed.abs() / 1.2);
                self.clod_acc[i] += rate * dt;
                while self.clod_acc[i] >= 1.0 {
                    self.clod_acc[i] -= 1.0;
                    let phi = self.rng.range(0.6, 1.8);
                    let radial = -w.fwd * dir_sign * phi.sin() - up * phi.cos();
                    let tangent = -w.fwd * dir_sign * phi.cos() + up * phi.sin();
                    let pos = hub + radial * (crate::vehicle::sp().wheel_r + 0.03) + out_side * self.rng.sf() * 0.2;
                    let fling = surf_speed.abs() * self.rng.range(0.45, 0.95) + slip.min(4.0) * 0.3;
                    let vel = hub_vel * 0.5 + tangent * fling + out_side * self.rng.sf() * 0.8 * (1.0 + fling * 0.1) + self.rng.unit_vec() * 0.5;
                    let g = self.rng.range(0.75, 1.15);
                    let wet = s.wet;
                    let size = self.rng.range(0.03, 0.06) * (1.0 + self.rng.f().powi(3) * 1.6);
                    let np = Particle { pos, vel, age: 0.0, life: self.rng.range(2.5, 4.0), size, kind: Kind::Clod, color: [0.19 * g * (1.0 - wet * 0.3), 0.125 * g * (1.0 - wet * 0.3), 0.072 * g], seed: self.rng.f(), wet, bounced: false };
                    self.spawn(np);
                }
                // ---- a brown haze of fine spray when a wheel really spins in the wet
                let rate = wetmud * (0.4 + s.wet) * ((slip - 0.6).clamp(0.0, 8.0) * 6.0 + speed * 0.5) * saturate(w.load / 6000.0);
                self.haze_acc[i] += rate * dt;
                while self.haze_acc[i] >= 1.0 {
                    self.haze_acc[i] -= 1.0;
                    let pos = w.contact - w.fwd * dir_sign * 0.45 + out_side * self.rng.sf() * 0.25 + Vec3::Y * 0.25;
                    let vel = hub_vel * 0.3 - w.fwd * dir_sign * surf_speed.abs() * self.rng.range(0.15, 0.4) + Vec3::Y * self.rng.range(0.6, 2.2) + self.rng.unit_vec() * 0.6;
                    let np = Particle { pos, vel, age: 0.0, life: self.rng.range(0.7, 1.5), size: self.rng.range(0.22, 0.5), kind: Kind::Mist, color: [0.2, 0.14, 0.085], seed: self.rng.f(), wet: 0.0, bounced: false };
                    self.spawn(np);
                }
                // ---- dust on dry ground
                let dry = (s.dirt + s.rock * 0.5 + s.forest * 0.3) * (1.0 - s.wet).powi(2) * (1.0 - saturate(w.water * 20.0));
                let rate = dry * (speed * 0.9 + slip * 5.0).min(22.0) * saturate((speed + slip - 1.5) / 3.0);
                self.acc[8 + i] += rate * dt;
                while self.acc[8 + i] >= 1.0 {
                    self.acc[8 + i] -= 1.0;
                    let pos = w.contact - w.fwd * dir_sign * 0.3 + out_side * self.rng.sf() * 0.2 + Vec3::Y * 0.1;
                    let vel = hub_vel * 0.25 - w.fwd * dir_sign * (0.5 + slip * 0.3) + Vec3::Y * self.rng.range(0.3, 1.0) + self.rng.unit_vec() * 0.5;
                    let np = Particle { pos, vel, age: 0.0, life: self.rng.range(1.6, 3.4), size: self.rng.range(0.35, 0.7), kind: Kind::Dust, color: [0.42, 0.34, 0.25], seed: self.rng.f(), wet: 0.0, bounced: false };
                    self.spawn(np);
                }
            }
            self.prev_sunk[i] = if w.grounded { w.surface.sunk } else { 0.0 };
            // ---- mud packed in the tread comes off all round a fast wheel, over the top too
            if w.fling > 0.02 {
                self.fling_acc[i] += w.fling * 55.0 * dt;
                while self.fling_acc[i] >= 1.0 {
                    self.fling_acc[i] -= 1.0;
                    let phi = self.rng.range(0.3, 3.4);
                    let radial = -w.fwd * dir_sign * phi.sin() - up * phi.cos();
                    let tangent = -w.fwd * dir_sign * phi.cos() + up * phi.sin();
                    let pos = hub + radial * crate::vehicle::sp().wheel_r + out_side * self.rng.sf() * 0.18;
                    let fling = surf_speed.abs() * self.rng.range(0.5, 0.95);
                    let vel = hub_vel + tangent * fling + out_side * self.rng.sf() * 1.2 + self.rng.unit_vec() * 0.4;
                    let g = self.rng.range(0.75, 1.15);
                    let big = self.rng.chance(0.14);
                    let np = Particle {
                        pos,
                        vel,
                        age: 0.0,
                        life: self.rng.range(2.0, 3.5),
                        size: if big { self.rng.range(0.02, 0.05) } else { 0.004 + 0.014 * self.rng.f().powi(2) },
                        kind: if big { Kind::Clod } else { Kind::Mud },
                        color: [0.18 * g, 0.12 * g, 0.07 * g],
                        seed: self.rng.f(),
                        wet: 0.7,
                        bounced: false,
                    };
                    self.spawn(np);
                }
            }
            // ---- water spray
            if w.water > 0.03 {
                let depth = saturate(w.water / 0.5);
                let energy = speed * 1.6 + surf_speed.abs() * 0.9;
                let rate = (energy * 14.0 * (0.3 + depth)).min(260.0) * saturate((energy - 0.8) / 2.0);
                self.acc[16 + i] += rate * dt;
                let wl = hub.y - crate::vehicle::sp().wheel_r + w.water;
                while self.acc[16 + i] >= 1.0 {
                    self.acc[16 + i] -= 1.0;
                    let ang = self.rng.sf() * 1.4;
                    let along = w.fwd * ang.sin() * crate::vehicle::sp().wheel_r * 0.9;
                    let pos = Vec3::new(hub.x + along.x, wl + 0.02, hub.z + along.z) + out_side * self.rng.range(-0.1, 0.25);
                    let lateral = out_side * self.rng.range(0.4, 1.0) * (1.0 + speed * 0.28) + w.fwd * self.rng.sf() * 0.6 * (1.0 + surf_speed.abs() * 0.1) - w.fwd * dir_sign * surf_speed.abs() * 0.18;
                    let vel = hub_vel * 0.45 + lateral + Vec3::Y * self.rng.range(0.8, 2.6) * (0.6 + energy * 0.12).min(2.6);
                    let muddy = w.surface.mud;
                    let c = [lerp(0.62, 0.34, muddy), lerp(0.66, 0.27, muddy), lerp(0.66, 0.17, muddy)];
                    if self.rng.chance(0.62) {
                        let np = Particle { pos, vel, age: 0.0, life: self.rng.range(0.6, 1.5), size: self.rng.range(0.008, 0.026), kind: Kind::Drop, color: c, seed: self.rng.f(), wet: 0.0, bounced: false };
                    self.spawn(np);
                    } else {
                        let np = Particle { pos, vel: vel * 0.45, age: 0.0, life: self.rng.range(0.6, 1.3), size: self.rng.range(0.25, 0.6), kind: Kind::Mist, color: [c[0] * 1.2, c[1] * 1.2, c[2] * 1.2], seed: self.rng.f(), wet: 0.0, bounced: false };
                    self.spawn(np);
                    }
                }
            }
        }
        // ---- hitting water at speed throws up a sheet of spray
        for (i, w) in veh.wheels.iter().enumerate() {
            let was = self.prev_water[i];
            self.prev_water[i] = w.water;
            let hub_vel = veh.vel + veh.ang.cross(w.hub - veh.pos);
            let sp = hub_vel.length();
            if was < 0.04 && w.water > 0.08 && sp > 2.5 {
                let out_side = if w.az < 0.0 { -right } else { right };
                let wl = w.hub.y - crate::vehicle::sp().wheel_r + w.water;
                let n = ((sp * 9.0) as usize).min(70);
                let muddy = w.surface.mud;
                let c = [lerp(0.62, 0.34, muddy), lerp(0.66, 0.27, muddy), lerp(0.66, 0.17, muddy)];
                for k in 0..n {
                    let pos = Vec3::new(w.hub.x, wl + 0.03, w.hub.z) + w.fwd * self.rng.sf() * 0.4 + out_side * self.rng.range(-0.15, 0.3);
                    let fan = out_side * self.rng.range(0.3, 1.0) * (1.0 + sp * 0.35) + hub_vel.normalize_or_zero() * self.rng.range(0.2, 0.9) * sp * 0.5;
                    let vel = fan + Vec3::Y * self.rng.range(1.2, 3.6) * (0.5 + sp * 0.12).min(1.8) + self.rng.unit_vec() * 0.5;
                    let np = if k % 3 != 0 {
                        Particle { pos, vel, age: 0.0, life: self.rng.range(0.7, 1.6), size: self.rng.range(0.01, 0.03), kind: Kind::Drop, color: c, seed: self.rng.f(), wet: 0.0, bounced: false }
                    } else {
                        Particle { pos, vel: vel * 0.5, age: 0.0, life: self.rng.range(0.8, 1.5), size: self.rng.range(0.3, 0.7), kind: Kind::Mist, color: [c[0] * 1.2, c[1] * 1.2, c[2] * 1.2], seed: self.rng.f(), wet: 0.0, bounced: false }
                    };
                    self.spawn(np);
                }
            }
        }
        // ---- a bow wave breaks over the bumper when wading fast
        let nose = veh.chassis_point(Vec3::new(3.35, 0.8, 0.0));
        if let Some(wl) = terrain.water(nose.x, nose.z) {
            let d = wl - nose.y;
            let sp = veh.speed_fwd;
            if d > 0.0 && sp > 1.5 {
                self.misc_acc[0] += (sp * 30.0 * saturate(d / 0.3)).min(220.0) * dt;
                while self.misc_acc[0] >= 1.0 {
                    self.misc_acc[0] -= 1.0;
                    let z = self.rng.sf();
                    let pos = veh.chassis_point(Vec3::new(3.45, 0.0, z * 1.15));
                    let pos = Vec3::new(pos.x, wl + 0.03, pos.z);
                    let vel = veh.forward() * sp * self.rng.range(0.5, 1.0) + right * z * sp * 0.5 + Vec3::Y * self.rng.range(0.8, 2.4) + self.rng.unit_vec() * 0.4;
                    let np = if self.rng.chance(0.6) {
                        Particle { pos, vel, age: 0.0, life: self.rng.range(0.6, 1.3), size: self.rng.range(0.01, 0.028), kind: Kind::Drop, color: [0.6, 0.63, 0.62], seed: self.rng.f(), wet: 0.0, bounced: false }
                    } else {
                        Particle { pos, vel: vel * 0.45, age: 0.0, life: self.rng.range(0.7, 1.3), size: self.rng.range(0.3, 0.6), kind: Kind::Mist, color: [0.72, 0.75, 0.74], seed: self.rng.f(), wet: 0.0, bounced: false }
                    };
                    self.spawn(np);
                }
            }
        }
        // ---- wet mud drips and drops off the bodywork
        if veh.dirt > 0.3 && veh.mud_wet > 0.25 {
            let jolt = (veh.vel.length() * 0.15).min(1.5);
            self.misc_acc[1] += veh.dirt * veh.mud_wet * (3.0 + jolt * 6.0) * dt;
            while self.misc_acc[1] >= 1.0 {
                self.misc_acc[1] -= 1.0;
                let lp = Vec3::new(self.rng.range(-3.8, 3.2), self.rng.range(0.6, 0.95), if self.rng.chance(0.5) { -1.0 } else { 1.0 } * self.rng.range(0.7, 1.2));
                let pos = veh.chassis_point(lp);
                let vel = veh.vel + veh.ang.cross(pos - veh.pos) + self.rng.unit_vec() * 0.3;
                let g = self.rng.range(0.8, 1.1);
                let big = self.rng.chance(0.25);
                let np = Particle { pos, vel, age: 0.0, life: 2.0, size: if big { self.rng.range(0.02, 0.04) } else { self.rng.range(0.006, 0.014) }, kind: if big { Kind::Clod } else { Kind::Mud }, color: [0.17 * g, 0.115 * g, 0.068 * g], seed: self.rng.f(), wet: 1.0, bounced: true };
                self.spawn(np);
            }
        }
        // ---- exhaust
        let load = veh.engine_load;
        let rate = 5.0 + veh.rpm() / 250.0 + load * 30.0;
        // (an electric car only smokes while its generator runs, and then hardly at all)
        let rate = if crate::vehicle::sp().ch.electric { if veh.gen_rpm > 600.0 { 1.5 } else { 0.0 } } else { rate };
        self.acc[24] += rate * dt;
        let pipe = veh.exhaust();
        while self.acc[24] >= 1.0 {
            self.acc[24] -= 1.0;
            let vel = veh.vel * 0.6 + veh.up() * self.rng.range(1.5, 3.5) * (0.5 + load) + self.rng.unit_vec() * 0.3;
            let dark = lerp(0.42, 0.14, load);
            let np = Particle { pos: pipe, vel, age: 0.0, life: self.rng.range(1.0, 2.4) * (0.6 + load * 0.8), size: self.rng.range(0.07, 0.13), kind: Kind::Smoke, color: [dark, dark, dark * 1.05], seed: self.rng.f(), wet: 0.0, bounced: false };
                    self.spawn(np);
        }
        // ---- crash damage: steam from a holed radiator, oily smoke from a hurt engine
        if veh.radiator_leak > 0.15 {
            self.acc[25] += veh.radiator_leak * 15.0 * dt;
            while self.acc[25] >= 1.0 {
                self.acc[25] -= 1.0;
                let pos = veh.chassis_point(Vec3::new(3.05, 1.2 + self.rng.f() * 0.2, self.rng.sf() * 0.35));
                let vel = veh.vel * 0.5 + Vec3::Y * self.rng.range(0.8, 2.2) + self.rng.unit_vec() * 0.4;
                // a thin plume that rises and thins out, not a fog bank
                let np = Particle { pos, vel, age: 0.0, life: self.rng.range(0.9, 1.9), size: self.rng.range(0.09, 0.18), kind: Kind::Smoke, color: [0.74, 0.75, 0.77], seed: self.rng.f(), wet: 0.0, bounced: false };
                self.spawn(np);
            }
        }
        if veh.engine_health < 0.6 {
            self.acc[26] += (0.6 - veh.engine_health) * 45.0 * dt;
            while self.acc[26] >= 1.0 {
                self.acc[26] -= 1.0;
                let pos = veh.chassis_point(Vec3::new(2.2 + self.rng.sf() * 0.6, 1.45, self.rng.sf() * 0.5));
                let vel = veh.vel * 0.5 + Vec3::Y * self.rng.range(0.6, 1.6) + self.rng.unit_vec() * 0.3;
                let np = Particle { pos, vel, age: 0.0, life: self.rng.range(1.5, 3.2), size: self.rng.range(0.15, 0.3), kind: Kind::Smoke, color: [0.05, 0.05, 0.055], seed: self.rng.f(), wet: 0.0, bounced: false };
                self.spawn(np);
            }
        }
        let _ = terrain;
    }

    /// Leaves drifting down where broadleaf trees stand (`leafy` 0..1 at the camera).
    pub fn leaves(&mut self, cam: Vec3, leafy: f32, wind: f32, dt: f32) {
        self.misc_acc[3] += leafy * (1.2 + wind * 5.0) * dt;
        while self.misc_acc[3] >= 1.0 {
            self.misc_acc[3] -= 1.0;
            let a = self.rng.range(0.0, 6.283);
            let r = 3.0 + self.rng.f().sqrt() * 15.0;
            let pos = cam + Vec3::new(a.cos() * r, self.rng.range(3.0, 9.0), a.sin() * r);
            let c = [[0.62, 0.48, 0.1], [0.55, 0.3, 0.08], [0.45, 0.42, 0.12], [0.6, 0.38, 0.07]][self.rng.int(4) as usize];
            let np = Particle { pos, vel: Vec3::ZERO, age: 0.0, life: 16.0, size: self.rng.range(0.022, 0.034), kind: Kind::Leaf, color: c, seed: self.rng.f(), wet: 0.0, bounced: false };
            self.spawn(np);
        }
    }

    /// Rain falling in a column round the camera.
    pub fn rain(&mut self, cam: Vec3, wind: Vec3, intensity: f32, dt: f32) {
        self.misc_acc[2] += intensity * 1400.0 * dt;
        while self.misc_acc[2] >= 1.0 {
            self.misc_acc[2] -= 1.0;
            let a = self.rng.range(0.0, 6.283);
            let r = 2.2 + self.rng.f().sqrt() * 12.0;
            let pos = cam + Vec3::new(a.cos() * r, self.rng.range(1.5, 7.5), a.sin() * r);
            let vel = Vec3::new(wind.x * 1.6 + self.rng.sf() * 0.3, -self.rng.range(9.5, 12.0), wind.z * 1.6 + self.rng.sf() * 0.3);
            let np = Particle { pos, vel, age: 0.0, life: 1.1, size: self.rng.range(0.003, 0.005), kind: Kind::Rain, color: [0.72, 0.76, 0.8], seed: self.rng.f(), wet: 0.0, bounced: false };
            self.spawn(np);
        }
    }

    /// Slow wood smoke from a chimney (`slot` distinguishes the emitters).
    pub fn chimney(&mut self, pos: Vec3, dt: f32, slot: usize) {
        let k = 27 + slot.min(4);
        self.acc[k] += 5.0 * dt;
        while self.acc[k] >= 1.0 {
            self.acc[k] -= 1.0;
            let vel = Vec3::new(self.rng.sf() * 0.15, self.rng.range(0.5, 0.9), self.rng.sf() * 0.15);
            let g = self.rng.range(0.5, 0.62);
            let np = Particle { pos, vel, age: 0.0, life: self.rng.range(5.0, 8.0), size: self.rng.range(0.18, 0.3), kind: Kind::Smoke, color: [g, g, g * 1.04], seed: self.rng.f(), wet: 0.0, bounced: false };
            self.spawn(np);
        }
    }

    /// Shards from a broken window.
    pub fn glass_burst(&mut self, pos: Vec3, vel: Vec3) {
        for _ in 0..70 {
            let v = vel * 0.6 + self.rng.unit_vec() * self.rng.range(0.5, 3.5);
            let np = Particle { pos: pos + self.rng.unit_vec() * 0.25, vel: v, age: 0.0, life: self.rng.range(0.6, 1.6), size: self.rng.range(0.008, 0.022), kind: Kind::Drop, color: [0.75, 0.85, 0.85], seed: self.rng.f(), wet: 0.0, bounced: false };
            self.spawn(np);
        }
    }

    /// Debris and dust thrown up by a crash or a falling tree.
    pub fn impact_burst(&mut self, pos: Vec3, vel: Vec3, strength: f32) {
        let n = (strength * 14.0).clamp(4.0, 60.0) as usize;
        for _ in 0..n {
            let v = vel * 0.3 + self.rng.unit_vec() * self.rng.range(0.5, 2.5) + Vec3::Y * 1.0;
            let np = Particle { pos: pos + self.rng.unit_vec() * 0.3, vel: v, age: 0.0, life: self.rng.range(1.2, 2.6), size: self.rng.range(0.3, 0.6), kind: Kind::Dust, color: [0.42, 0.36, 0.28], seed: self.rng.f(), wet: 0.0, bounced: false };
            self.spawn(np);
            let v2 = vel * 0.5 + self.rng.unit_vec() * self.rng.range(1.0, 4.0) + Vec3::Y * 1.5;
            let np = Particle { pos, vel: v2, age: 0.0, life: self.rng.range(0.7, 1.6), size: self.rng.range(0.012, 0.035), kind: Kind::Mud, color: [0.2, 0.15, 0.1], seed: self.rng.f(), wet: 0.0, bounced: false };
            self.spawn(np);
        }
    }

    pub fn update(&mut self, dt: f32, terrain: &Terrain, wind: Vec3) {
        // clods that burst a little on landing: (position, velocity, size, colour, wetness)
        let mut splats: Vec<(Vec3, Vec3, f32, [f32; 3], f32)> = Vec::new();
        let mut i = 0;
        while i < self.list.len() {
            let p = &mut self.list[i];
            p.age += dt;
            let mut dead = p.age >= p.life;
            match p.kind {
                Kind::Leaf => {
                    // flutter: slides from side to side as it sinks
                    let ph = p.seed * 40.0 + p.age * (2.2 + p.seed * 2.0);
                    let slide = Vec3::new(ph.sin(), 0.0, (ph * 0.83 + 1.3).cos()) * 0.55;
                    p.vel = Vec3::new(wind.x * 0.5 + slide.x, -0.55 - 0.25 * (ph * 2.0).cos().abs(), wind.z * 0.5 + slide.z);
                    p.pos += p.vel * dt;
                    if p.age > 0.3 {
                        let g = terrain.solid(p.pos.x, p.pos.z).0;
                        if p.pos.y < g + 0.01 {
                            dead = true;
                        }
                    }
                }
                Kind::Rain => {
                    p.pos += p.vel * dt;
                    if p.age > 0.1 {
                        let g = terrain.solid(p.pos.x, p.pos.z).0;
                        if p.pos.y < g {
                            dead = true;
                        }
                    }
                }
                Kind::Mud | Kind::Drop | Kind::Clod | Kind::Sheet => {
                    p.vel.y -= 9.81 * dt;
                    let drag = match p.kind {
                        Kind::Drop => 1.2,
                        Kind::Sheet => 0.9,
                        Kind::Clod => 0.12,
                        _ => 0.35,
                    };
                    p.vel *= 1.0 - drag * dt;
                    p.pos += p.vel * dt;
                    if p.age > 0.08 {
                        let g = terrain.solid(p.pos.x, p.pos.z).0;
                        let wl = terrain.world.water_level(p.pos.x, p.pos.z);
                        if p.pos.y < g.max(wl) && (p.vel.y < 0.0 || p.age > 0.5) {
                            if wl > g + 0.004 {
                                dead = true;
                                if self.water_hits.len() < 256 {
                                    self.water_hits.push((p.pos, p.size));
                                }
                            } else if p.kind == Kind::Clod && !p.bounced && p.vel.length() > 3.0 {
                                // a hard landing: one dull bounce, most of the speed gone
                                p.bounced = true;
                                p.pos.y = g + 0.005;
                                p.vel = Vec3::new(p.vel.x * 0.35, -p.vel.y * 0.2, p.vel.z * 0.35);
                                splats.push((p.pos, p.vel, p.size, p.color, p.wet));
                            } else {
                                dead = true;
                                if p.kind == Kind::Clod && self.ground_hits.len() < 64 {
                                    self.ground_hits.push((p.pos, p.size));
                                }
                            }
                        }
                    }
                }
                Kind::Mist => {
                    p.vel.y -= 2.5 * dt;
                    p.vel *= 1.0 - 2.2 * dt;
                    p.pos += (p.vel + wind * 0.3) * dt;
                    p.size += dt * 0.9;
                }
                Kind::Dust => {
                    p.vel *= 1.0 - 1.6 * dt;
                    p.vel.y += 0.15 * dt;
                    p.pos += (p.vel + wind * 0.6) * dt;
                    p.size += dt * 0.75;
                }
                Kind::Smoke => {
                    p.vel *= 1.0 - 1.4 * dt;
                    p.vel.y += 0.9 * dt;
                    p.pos += (p.vel + wind * 0.5) * dt;
                    p.size += dt * 0.55;
                }
            }
            if dead {
                self.list.swap_remove(i);
            } else {
                i += 1;
            }
        }
        for (pos, vel, size, color, wet) in splats {
            for _ in 0..3 {
                let v = Vec3::new(vel.x, 0.0, vel.z) * self.rng.range(0.3, 1.2) + self.rng.unit_vec() * 0.9 + Vec3::Y * self.rng.range(0.6, 1.8);
                let np = Particle { pos: pos + Vec3::Y * 0.02, vel: v, age: 0.0, life: self.rng.range(0.4, 0.9), size: size * self.rng.range(0.2, 0.4), kind: Kind::Mud, color, seed: self.rng.f(), wet, bounced: false };
                self.spawn(np);
            }
        }
    }

    pub fn instances(&self, out: &mut Vec<ParticleInst>) {
        out.clear();
        for p in &self.list {
            let t = p.age / p.life;
            let (alpha, soft, stretch, lit) = match p.kind {
                Kind::Mud => (1.0 - smoothstep(0.85, 1.0, t), 0.0, 0.0085, 1.0),
                // lumps are drawn as solid meshes (see `clods`)
                Kind::Clod => continue,
                Kind::Sheet => (1.0, t, 0.022, 1.0),
                Kind::Drop => ((1.0 - smoothstep(0.6, 1.0, t)) * 0.2, 0.3, 0.016, 1.1),
                Kind::Rain => (0.13, 0.3, 0.022, 1.4),
                Kind::Leaf => (smoothstep(0.0, 0.05, t) * (1.0 - smoothstep(0.9, 1.0, t)), 0.0, 0.0, 1.0),
                Kind::Mist => (smoothstep(0.0, 0.12, t) * (1.0 - t).powi(2) * 0.15, 1.0, 0.0, 1.0),
                Kind::Dust => (smoothstep(0.0, 0.15, t) * (1.0 - t).powf(1.5) * 0.26, 1.0, 0.0, 1.0),
                Kind::Smoke => (smoothstep(0.0, 0.1, t) * (1.0 - t).powf(1.6) * 0.16, 1.0, 0.0, 0.9),
            };
            // the ragged outline of a lump only fills part of its quad
            let size = if matches!(p.kind, Kind::Mud | Kind::Clod) { p.size * 1.5 } else { p.size };
            out.push(ParticleInst { pos_size: [p.pos.x, p.pos.y, p.pos.z, size], vel_stretch: [p.vel.x, p.vel.y, p.vel.z, stretch], color: [p.color[0], p.color[1], p.color[2], alpha], params: [soft, lit, p.seed, match p.kind { Kind::Mud => 1.1 + p.wet * 0.9, Kind::Leaf => 1.0 + p.wet * 0.04, Kind::Sheet => 3.0 + p.wet * 0.9, _ => 0.0 }] });
        }
    }

    /// The lumps of mud in the air, as solid tumbling bodies: (position, spin axis, angle, size, colour, seed).
    pub fn clods(&self, mut f: impl FnMut(Vec3, Vec3, f32, f32, [f32; 3], f32)) {
        for p in &self.list {
            if p.kind == Kind::Clod {
                let s = p.seed * 97.0;
                let axis = Vec3::new(s.sin(), (s * 1.7).cos(), (s * 2.3).sin()).normalize_or(Vec3::X);
                let spin = if p.bounced { 3.0 } else { 9.0 + p.seed * 9.0 };
                f(p.pos, axis, s + p.age * spin, p.size, p.color, p.seed);
            }
        }
    }

    /// Lights seen as points of glare: added after everything else each frame (`power` in the lamp's own units).
    pub fn glows(out: &mut Vec<ParticleInst>, lights: &[(Vec3, [f32; 3], f32, f32)]) {
        for (p, c, size, power) in lights {
            out.push(ParticleInst { pos_size: [p.x, p.y, p.z, *size], vel_stretch: [0.0; 4], color: [c[0] * power, c[1] * power, c[2] * power, 0.0], params: [0.0, 0.0, 0.0, -1.0] });
        }
    }
}

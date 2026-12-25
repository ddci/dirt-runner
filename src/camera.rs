//! Camera controller: smooth chase camera with free orbit, plus attached views.
use crate::render::Camera;
use crate::terrain::Terrain;
use crate::util::*;
use crate::vehicle::Vehicle;
use glam::{Quat, Vec3};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CamMode {
    Chase,
    Cabin,
    Bumper,
    Wheel,
}

pub struct CameraCtl {
    pub mode: CamMode,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub look_yaw: f32,
    pub look_pitch: f32,
    target: Vec3,
    pos: Vec3,
    rot: Quat,
    idle: f32,
    init: bool,
    pub fov: f32,
    orbit_locked: bool,
    eff_dist: f32,
    pub intro_view: bool,
}

impl CameraCtl {
    pub fn new() -> CameraCtl {
        CameraCtl { mode: CamMode::Chase, yaw: 0.0, pitch: -0.2, dist: 12.0, look_yaw: 0.0, look_pitch: 0.0, target: Vec3::ZERO, pos: Vec3::ZERO, rot: Quat::IDENTITY, idle: 10.0, init: false, fov: 55.0, orbit_locked: false, eff_dist: 12.0, intro_view: false }
    }
    pub fn set_orbit(&mut self, yaw: f32, pitch: f32, dist: f32) {
        self.yaw = yaw;
        self.pitch = pitch;
        self.dist = dist;
        self.orbit_locked = true;
    }
    pub fn next_mode(&mut self) {
        self.mode = match self.mode {
            CamMode::Chase => CamMode::Cabin,
            CamMode::Cabin => CamMode::Bumper,
            CamMode::Bumper => CamMode::Wheel,
            CamMode::Wheel => CamMode::Chase,
        };
        self.look_yaw = 0.0;
        self.look_pitch = 0.0;
        self.init = false;
    }

    pub fn update(&mut self, dt: f32, veh: &Vehicle, terrain: &Terrain, mouse: (f32, f32), scroll: f32, aspect: f32) -> Camera {
        let sens = 0.0026;
        let moved = mouse.0.abs() + mouse.1.abs() > 0.0;
        self.idle = if moved { 0.0 } else { self.idle + dt };
        let f = veh.forward();
        let veh_yaw = (-f.z).atan2(f.x);
        match self.mode {
            CamMode::Chase => {
                self.yaw -= mouse.0 * sens;
                self.pitch = (self.pitch - mouse.1 * sens).clamp(-1.25, 0.45);
                self.dist = (self.dist * (1.0 - scroll * 0.1)).clamp(if crate::vehicle::sp().ch.electric { 4.0 } else { 6.0 }, 32.0);
                if !self.init && !self.orbit_locked && !self.intro_view {
                    self.yaw = veh_yaw;
                }
                // drift back behind the vehicle when the player leaves the mouse alone
                let speed = veh.speed_fwd;
                if moved {
                    self.intro_view = false;
                }
                if (self.idle > 4.0 || self.intro_view) && speed.abs() > 1.2 && !self.orbit_locked {
                    let want = if speed < -1.0 { veh_yaw + std::f32::consts::PI } else { veh_yaw };
                    let mut d = (want - self.yaw).rem_euclid(std::f32::consts::TAU);
                    if d > std::f32::consts::PI {
                        d -= std::f32::consts::TAU;
                    }
                    self.yaw += d * damp(1.3 * saturate(speed.abs() / 5.0), dt);
                    self.pitch += (-0.2 - self.pitch) * damp(0.5, dt);
                }
                let tgt = veh.chassis_point(Vec3::new(-0.3, crate::vehicle::sp().ch.cam_h, 0.0));
                if !self.init {
                    self.target = tgt;
                    self.init = true;
                }
                // horizontal follow is tight, vertical is soft so bumps do not shake the view
                let k_h = damp(14.0, dt);
                let k_v = damp(4.0, dt);
                self.target.x += (tgt.x - self.target.x) * k_h;
                self.target.z += (tgt.z - self.target.z) * k_h;
                self.target.y += (tgt.y - self.target.y) * k_v;
                let dir = Vec3::new(self.yaw.cos() * self.pitch.cos(), self.pitch.sin(), -self.yaw.sin() * self.pitch.cos());
                // pull the camera in when tree crowns or trunks would block the view
                let mut free = self.dist;
                let steps = 14;
                'march: for i in 1..=steps {
                    let d = self.dist * i as f32 / steps as f32;
                    let p = self.target - dir * d;
                    let g = terrain.world.base_h(p.x, p.z);
                    let mut hit = false;
                    terrain.world.cyls_near(p.x, p.z, |c| {
                        if c.r < 0.1 || c.top < g + 3.0 {
                            return;
                        }
                        let dd = ((p.x - c.x).powi(2) + (p.z - c.z).powi(2)).sqrt();
                        let crown = if p.y > g + 2.3 { 1.9 } else { c.r + 0.35 };
                        if dd < crown {
                            hit = true;
                        }
                    });
                    if hit {
                        free = (d - self.dist / steps as f32).max(5.5);
                        break 'march;
                    }
                }
                let rate = if free < self.eff_dist { 9.0 } else { 1.6 };
                self.eff_dist += (free - self.eff_dist) * damp(rate, dt);
                if !self.eff_dist.is_finite() || self.eff_dist <= 0.0 {
                    self.eff_dist = self.dist;
                }
                let mut pos = self.target - dir * self.eff_dist.min(self.dist);
                // keep above ground and water
                let g = terrain.solid(pos.x, pos.z).0.max(terrain.world.water_level(pos.x, pos.z));
                if pos.y < g + 0.6 {
                    pos.y = g + 0.6;
                }
                let look = (self.target + Vec3::Y * 0.3 - pos).normalize();
                self.fov = 55.0 + saturate(speed.abs() / 22.0) * 7.0;
                Camera { pos, dir: look, up: Vec3::Y, fov_y: self.fov.to_radians(), near: 0.2, aspect }
            }
            _ => {
                self.look_yaw = (self.look_yaw - mouse.0 * sens).clamp(-2.6, 2.6);
                self.look_pitch = (self.look_pitch - mouse.1 * sens).clamp(-0.9, 0.7);
                if self.idle > 3.0 {
                    self.look_yaw *= 1.0 - damp(2.0, dt);
                    self.look_pitch *= 1.0 - damp(2.0, dt);
                }
                let (local, base_yaw, base_pitch, fov) = match self.mode {
                    CamMode::Cabin => (crate::vehicle::sp().eye, 0.0, -0.06, 74.0),
                    CamMode::Bumper => (crate::vehicle::sp().ch.bumper_cam, 0.0, -0.03, 72.0),
                    _ => (Vec3::new(4.4, 0.65, -3.1), -2.05, -0.08, 60.0),
                };
                let pos = veh.chassis_point(local);
                // smooth the chassis orientation a little to take the harshness out of the ride
                if !self.init {
                    self.rot = veh.rot;
                    self.init = true;
                }
                self.rot = self.rot.slerp(veh.rot, damp(if self.mode == CamMode::Bumper { 9.0 } else { 40.0 }, dt));
                let yaw = base_yaw + self.look_yaw;
                let pitch = base_pitch + self.look_pitch;
                let d_local = Vec3::new(yaw.cos() * pitch.cos(), pitch.sin(), -yaw.sin() * pitch.cos());
                let dir = (self.rot * d_local).normalize();
                let up = (self.rot * Vec3::Y).lerp(Vec3::Y, if self.mode == CamMode::Cabin { 0.0 } else { 0.5 }).normalize();
                self.pos = pos;
                self.fov = fov;
                Camera { pos, dir, up, fov_y: fov.to_radians(), near: 0.05, aspect }
            }
        }
    }
}

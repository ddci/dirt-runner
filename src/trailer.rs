//! A single-axle trailer: its own rigid body on two wheels, coupled to the truck's hitch by a stiff
//! spring. It drags in mud, pulls back on climbs, swings out on a slide and jack-knifes in reverse.
use crate::mesh::*;
use crate::render::{Instance, ModelDesc, Renderer};
use crate::scene::Dyn;
use crate::terrain::Terrain;
use crate::texgen::*;
use crate::util::*;
use crate::vehicle::Vehicle;
use glam::{Mat3, Mat4, Quat, Vec2, Vec3};

const MASS: f32 = 1500.0;
/// roll, yaw, pitch inertia about the body axes
const INERTIA: Vec3 = Vec3::new(700.0, 2100.0, 1700.0);
const WHEEL_R: f32 = 0.5;
const WHEEL_W: f32 = 0.3;
/// wheel attach points (hub at rest travel) in body coordinates
const AXLE: [Vec3; 2] = [Vec3::new(-0.75, -0.42, -1.02), Vec3::new(-0.75, -0.42, 1.02)];
/// the eye at the end of the drawbar
const TIP: Vec3 = Vec3::new(2.75, -0.28, 0.0);
/// where the truck's hitch is, in chassis coordinates
pub const HITCH: Vec3 = Vec3::new(-4.05, 0.42, 0.0);
const DT: f32 = 1.0 / 240.0;
const TRAVEL: f32 = 0.22;

pub struct TrailerModels {
    body: usize,
    wheel: usize,
}

pub struct Trailer {
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub ang: Vec3,
    pub hitched: bool,
    /// slack still to be taken up after coupling (m)
    slack: f32,
    comp: [f32; 2],
    spin: [f32; 2],
    acc: f32,
    pub dirt: f32,
    /// average pull on the truck's hitch over the last frame (N)
    pub pull: Vec3,
    stamp: [Vec3; 2],
}

impl TrailerModels {
    pub fn build(r: &mut Renderer) -> TrailerModels {
        let op = |b: MeshBuilder| ModelDesc { opaque: b.finish(), cutout: Mesh::default() };
        let mut b = MeshBuilder::new();
        // frame and drawbar
        b.mat(L_RUBBER, M_DEFAULT, rgb(0.07, 0.07, 0.075), 0.55);
        for z in [-0.55f32, 0.55] {
            b.rbox(Vec3::new(-0.6, -0.22, z), Vec3::new(1.75, 0.06, 0.04), 0.01);
        }
        for x in [-2.3f32, -0.75, 0.6, 1.15] {
            b.rbox(Vec3::new(x, -0.22, 0.0), Vec3::new(0.04, 0.05, 1.0), 0.01);
        }
        for s in [-1.0f32, 1.0] {
            b.cyl(Vec3::new(1.15, -0.24, s * 0.55), Vec3::new(2.62, -0.28, 0.0), 0.04, 0.04, 8, false, false);
        }
        b.mat(L_WHITE, M_METAL, rgb(0.3, 0.3, 0.31), 0.4);
        let eye: Vec<Vec3> = (0..=12).map(|i| {
            let a = i as f32 / 12.0 * std::f32::consts::TAU;
            Vec3::new(2.75 + a.cos() * 0.07, -0.28, a.sin() * 0.07)
        }).collect();
        b.tube(&eye, &|_| 0.022, 6, false);
        // axle, springs, a jockey leg
        b.cyl(Vec3::new(-0.75, -0.42, -0.85), Vec3::new(-0.75, -0.42, 0.85), 0.055, 0.055, 10, false, false);
        b.cyl(Vec3::new(1.9, -0.26, 0.2), Vec3::new(1.9, -0.62, 0.2), 0.03, 0.03, 8, false, true);
        // deck and drop sides
        b.mat(L_PLANKS, M_DEFAULT, rgb(0.5, 0.45, 0.38), 0.0);
        b.uv_scale = 0.6;
        b.rbox(Vec3::new(-0.6, -0.13, 0.0), Vec3::new(1.78, 0.03, 1.08), 0.008);
        b.mat(L_PAINTED, M_DEFAULT, rgb(0.42, 0.5, 0.62), 0.0);
        b.uv_scale = 0.7;
        for s in [-1.0f32, 1.0] {
            b.rbox(Vec3::new(-0.6, 0.12, s * 1.08), Vec3::new(1.78, 0.22, 0.022), 0.008);
            b.rbox(Vec3::new(-0.6 + s * 1.78, 0.12, 0.0), Vec3::new(0.022, 0.22, 1.08), 0.008);
        }
        b.mat(L_RUBBER, M_DEFAULT, rgb(0.07, 0.07, 0.075), 0.55);
        for x in [-2.38f32, -1.2, 0.0, 1.18] {
            for s in [-1.0f32, 1.0] {
                b.rbox(Vec3::new(x, 0.12, s * 1.105), Vec3::new(0.03, 0.26, 0.012), 0.005);
            }
        }
        // mudguards
        for s in [-1.0f32, 1.0] {
            let arc: Vec<Vec3> = (0..=8).map(|i| {
                let a = 0.25 + i as f32 / 8.0 * 2.6;
                Vec3::new(-0.75 + a.cos() * 0.6, -0.42 + a.sin() * 0.6, s * 1.02)
            }).collect();
            for w in arc.windows(2) {
                let m = (w[0] + w[1]) * 0.5;
                let d = w[1] - w[0];
                b.with(Mat4::from_translation(m) * Mat4::from_rotation_z(d.y.atan2(d.x)), |b| b.rbox(Vec3::ZERO, Vec3::new(d.length() * 0.52, 0.008, 0.17), 0.004));
            }
        }
        // the load: hay bales stacked three deep, lashed down with two straps
        {
            use crate::debris::{strap_line, strap_mesh, surface_points, Shape};
            let mut rng = Rng::new(5150);
            let mut pts: Vec<Vec3> = Vec::new();
            let mut bale = |b: &mut MeshBuilder, c: Vec3, along_x: bool, rng: &mut Rng| {
                let h = if along_x { Vec3::new(0.56, 0.22, 0.25) } else { Vec3::new(0.25, 0.22, 0.56) };
                let c = c + Vec3::new(rng.sf() * 0.02, 0.0, rng.sf() * 0.02);
                let yaw = rng.sf() * 0.05;
                let g = rng.range(0.85, 1.1);
                b.mat(L_HAY, M_DEFAULT, rgb(0.95 * g, 0.9 * g, 0.78 * g), 0.0);
                b.uv_scale = 0.9;
                b.with(Mat4::from_translation(c) * Mat4::from_rotation_y(yaw), |b| {
                    b.rbox(Vec3::ZERO, h, 0.035);
                    // two strings round every bale
                    b.mat(L_WHITE, M_DEFAULT, rgb(0.2, 0.3, 0.5), 0.8);
                    for t in [-0.45f32, 0.45] {
                        let (e, o) = if along_x { (Vec3::new(0.006, 0.225, 0.255), Vec3::new(t * 0.62, 0.0, 0.0)) } else { (Vec3::new(0.255, 0.225, 0.006), Vec3::new(0.0, 0.0, t * 0.62)) };
                        b.boxx(o, e);
                    }
                });
                surface_points(Shape::Box(h), c, Quat::from_rotation_y(yaw), &mut pts);
            };
            let deck = -0.1;
            for ix in 0..3 {
                for iz in 0..4 {
                    bale(&mut b, Vec3::new(-1.73 + ix as f32 * 1.14, deck + 0.22, -0.765 + iz as f32 * 0.51), true, &mut rng);
                }
            }
            for ix in 0..6 {
                for iz in 0..2 {
                    if ix == 5 && iz == 1 {
                        continue;
                    }
                    bale(&mut b, Vec3::new(-2.0 + ix as f32 * 0.52, deck + 0.665, -0.57 + iz as f32 * 1.14), false, &mut rng);
                }
            }
            for ix in 0..2 {
                for iz in 0..2 {
                    bale(&mut b, Vec3::new(-1.45 + ix as f32 * 1.14, deck + 1.11, -0.26 + iz as f32 * 0.52), true, &mut rng);
                }
            }
            let lines: Vec<(f32, Vec<Vec2>)> = [-1.75f32, -0.75, 0.2].iter().map(|x| (*x, strap_line(&pts, *x, 1.05, deck + 0.01))).collect();
            b.append(&strap_mesh(&lines, 1.05, deck + 0.01), Mat4::IDENTITY);
        }
        b.decal(decal::PLATE_TRAILER, Vec3::new(-2.424, -0.2, 0.0), Vec3::new(0.0, 0.0, 0.18), Vec3::new(0.0, 0.06, 0.0), 0.45);
        // tail lamps
        b.mat(L_WHITE, M_LAMP_TAIL, rgb(0.9, 0.04, 0.02), 0.2);
        for s in [-1.0f32, 1.0] {
            b.rbox(Vec3::new(-2.41, -0.2, s * 0.9), Vec3::new(0.012, 0.045, 0.07), 0.008);
        }
        let body = r.add_model(&op(b));
        // wheel: the truck's tyre, smaller
        let mut w = MeshBuilder::new();
        let src = crate::vehicle_mesh::wheel();
        let k = WHEEL_R / crate::vehicle_mesh::WHEEL_R;
        w.append(&src.opaque, Mat4::from_scale(Vec3::new(k, k, WHEEL_W / crate::vehicle_mesh::WHEEL_W)));
        let wheel = r.add_model(&op(w));
        TrailerModels { body, wheel }
    }
}

impl Trailer {
    pub fn new(pos: Vec3, yaw: f32) -> Trailer {
        Trailer { pos, rot: Quat::from_rotation_y(yaw), vel: Vec3::ZERO, ang: Vec3::ZERO, hitched: false, slack: 0.0, comp: [0.1; 2], spin: [0.0; 2], acc: 0.0, dirt: 0.1, pull: Vec3::ZERO, stamp: [Vec3::ZERO; 2] }
    }

    /// Stand the trailer behind the truck, drawbar on the hitch.
    pub fn park_behind(&mut self, veh: &Vehicle, terrain: &Terrain, gap: f32) {
        let f = veh.forward();
        let yaw = (-f.z).atan2(f.x);
        let fh = Vec3::new(f.x, 0.0, f.z).normalize_or(Vec3::X);
        let hitch = veh.chassis_point(HITCH);
        let p = hitch - fh * (TIP.x + gap);
        self.pos = Vec3::new(p.x, terrain.solid(p.x, p.z).0 + 0.95, p.z);
        self.rot = Quat::from_rotation_y(yaw);
        self.vel = veh.vel;
        self.ang = Vec3::ZERO;
        self.slack = 0.0;
    }

    pub fn point(&self, local: Vec3) -> Vec3 {
        self.pos + self.rot * local
    }

    /// Distance from the truck's hitch to the drawbar eye.
    pub fn gap(&self, veh: &Vehicle) -> f32 {
        (veh.chassis_point(HITCH) - self.point(TIP)).length()
    }

    /// Couple or uncouple. Returns false if the hitch is too far from the drawbar.
    pub fn toggle(&mut self, veh: &Vehicle) -> bool {
        if self.hitched {
            self.hitched = false;
            return true;
        }
        let d = self.gap(veh);
        if d > 2.2 {
            return false;
        }
        self.hitched = true;
        self.slack = d;
        true
    }

    pub fn update(&mut self, dt: f32, veh: &Vehicle, terrain: &mut Terrain) {
        self.acc = (self.acc + dt).min(0.05);
        let steps = (self.acc / DT) as usize;
        self.acc -= steps as f32 * DT;
        let mut pull = Vec3::ZERO;
        let hitch_end = veh.chassis_point(HITCH);
        let hitch_vel = veh.point_vel(hitch_end);
        let mut mud = 0.0;
        for k in 0..steps {
            // where the truck's hitch was at this instant of the frame
            let back = (steps - 1 - k) as f32 * DT;
            let hitch = hitch_end - hitch_vel * back;
            let r = Mat3::from_quat(self.rot);
            let (fwd, up, right) = (r.x_axis, r.y_axis, r.z_axis);
            let mut force = Vec3::new(0.0, -MASS * 9.81, 0.0);
            let mut torque = Vec3::ZERO;
            let mut add = |f: Vec3, at: Vec3, force: &mut Vec3, torque: &mut Vec3, pos: Vec3| {
                *force += f;
                *torque += (at - pos).cross(f);
            };
            // ---- wheels
            for (i, a) in AXLE.iter().enumerate() {
                let attach = self.pos + r * *a;
                // the hub rides up from its lowest position until the tyre clears the ground
                let low = attach - up * TRAVEL;
                let (g, rigid) = terrain.support(low.x, low.z);
                let comp = ((g + WHEEL_R - low.y) / up.y.max(0.3)).clamp(0.0, TRAVEL + 0.12);
                let rate = (comp - self.comp[i]) / DT;
                self.comp[i] = comp;
                let hub = low + up * comp.min(TRAVEL);
                let cp = Vec3::new(hub.x, g, hub.z);
                let v = self.vel + self.ang.cross(cp - self.pos);
                let wf = (fwd - Vec3::Y * fwd.y).normalize_or(Vec3::X);
                let wl = Vec3::new(-wf.z, 0.0, wf.x);
                if comp > 0.0 {
                    let over = (comp - TRAVEL).max(0.0);
                    let n = (1.1e5 * comp + 9.0e3 * rate.clamp(-3.0, 3.0) + over * 2.0e6).max(0.0);
                    let s = terrain.surface(cp.x, cp.z);
                    let soft = if rigid { 0.0 } else { s.softness() };
                    let mu = if rigid { 0.8 } else { s.mu() };
                    // free-rolling wheel: grip sideways, rolling resistance along
                    let (vl, vf) = (v.dot(wl), v.dot(wf));
                    let lat = (-vl * 9000.0).clamp(-mu * n, mu * n);
                    let crr = 0.02 + soft * 0.16 + s.sunk.clamp(0.0, 0.5) * 0.5 * saturate(s.mud * 1.5);
                    let roll = -vf / (vf.abs() + 0.15) * crr * n;
                    add(Vec3::Y * n + wl * lat + wf * roll, cp, &mut force, &mut torque, self.pos);
                    self.spin[i] += vf / WHEEL_R * DT;
                    mud += s.mud * (0.3 + s.wet) * vf.abs().min(4.0) * DT;
                    // ruts, once the wheel has moved on
                    if !rigid && (hub - self.stamp[i]).length() > 0.05 {
                        self.stamp[i] = hub;
                        let push = (s.max_sink * (0.2 + 0.2 * soft) * saturate(n / 9000.0) - s.sunk).clamp(0.0, 0.03);
                        let f2 = Vec2::new(wf.x, wf.z);
                        terrain.stamp_wheel(hub, f2, WHEEL_R, WHEEL_W, push, self.spin[i] * WHEEL_R, 0.012, vf.signum());
                    }
                }
                // water drags on a submerged wheel
                if let Some(wl_h) = terrain.water(hub.x, hub.z) {
                    let d = saturate((wl_h - (hub.y - WHEEL_R)) / (2.0 * WHEEL_R));
                    add(-v * v.length() * 120.0 * d + Vec3::Y * 1500.0 * d, hub, &mut force, &mut torque, self.pos);
                }
            }
            // ---- the body itself on the ground: drawbar foot, corners, belly
            for lp in [Vec3::new(1.9, -0.62, 0.2), Vec3::new(-2.4, -0.3, -1.0), Vec3::new(-2.4, -0.3, 1.0), Vec3::new(1.2, -0.3, -1.0), Vec3::new(1.2, -0.3, 1.0), Vec3::new(-0.7, 0.8, -0.9), Vec3::new(-0.7, 0.8, 0.9), TIP] {
                let p = self.pos + r * lp;
                let g = terrain.solid(p.x, p.z).0;
                let pen = g - p.y;
                if pen > 0.0 {
                    let v = self.vel + self.ang.cross(p - self.pos);
                    let n = (1.6e5 * pen.min(0.4) - 1.2e4 * v.y).max(0.0);
                    let vt = Vec3::new(v.x, 0.0, v.z);
                    add(Vec3::Y * n - vt / (vt.length() + 0.2) * 0.55 * n, p, &mut force, &mut torque, self.pos);
                }
            }
            // ---- trees, poles and walls: the trailer's outline is pushed out of anything solid
            for lp in [Vec3::new(1.2, 0.1, -1.1), Vec3::new(1.2, 0.1, 1.1), Vec3::new(-2.4, 0.1, -1.1), Vec3::new(-2.4, 0.1, 1.1), Vec3::new(-0.6, 0.1, -1.12), Vec3::new(-0.6, 0.1, 1.12), Vec3::new(-0.75, -0.3, -1.2), Vec3::new(-0.75, -0.3, 1.2)] {
                let p = self.pos + r * lp;
                let mut push = Vec3::ZERO;
                terrain.world.cyls_near(p.x, p.z, |cy| {
                    if cy.r <= 0.0 || cy.top < p.y {
                        return;
                    }
                    let d = Vec3::new(p.x - cy.x, 0.0, p.z - cy.z);
                    let dist = d.length();
                    let pen = cy.r + 0.06 - dist;
                    if pen > 0.0 && dist > 1e-3 {
                        push += d / dist * pen;
                    }
                });
                for bx in &terrain.world.boxes {
                    if bx.half.x <= 0.0 || bx.fragile {
                        continue;
                    }
                    let d = p - bx.center;
                    if d.x.abs() > bx.half.x + bx.half.z + 0.5 || d.z.abs() > bx.half.x + bx.half.z + 0.5 || d.y > bx.half.y {
                        continue;
                    }
                    let (sn, cs) = bx.yaw.sin_cos();
                    let (lx, lz) = (d.x * cs - d.z * sn, d.x * sn + d.z * cs);
                    let (ex, ez) = (bx.half.x - lx.abs(), bx.half.z - lz.abs());
                    if ex > 0.0 && ez > 0.0 {
                        // out through the nearer wall
                        let nl = if ex < ez { Vec3::new(lx.signum(), 0.0, 0.0) } else { Vec3::new(0.0, 0.0, lz.signum()) };
                        push += Vec3::new(nl.x * cs + nl.z * sn, 0.0, -nl.x * sn + nl.z * cs) * ex.min(ez);
                    }
                }
                let pen = push.length();
                if pen > 0.0 {
                    let n = push / pen;
                    let v = self.vel + self.ang.cross(p - self.pos);
                    let vn = v.dot(n);
                    let f = (3.0e5 * pen.min(0.3) - 2.2e4 * vn.min(0.0)).max(0.0);
                    let vt = v - n * vn;
                    add(n * f - vt / (vt.length() + 0.3) * 0.3 * f, p, &mut force, &mut torque, self.pos);
                }
            }
            // ---- the coupling
            if self.hitched {
                self.slack = (self.slack - 1.2 * DT).max(0.0);
                let tip = self.pos + r * TIP;
                let d = hitch - tip;
                let len = d.length();
                if len > self.slack && len > 1e-4 {
                    let dir = d / len;
                    let tv = self.vel + self.ang.cross(tip - self.pos);
                    let f = dir * (4.2e5 * (len - self.slack)) + (hitch_vel - tv) * 3.2e4;
                    // a coupling that is torn this far apart has let go
                    if len - self.slack > 1.4 {
                        self.hitched = false;
                    } else {
                        let f = f.clamp_length_max(2.6e5);
                        add(f, tip, &mut force, &mut torque, self.pos);
                        pull -= f;
                    }
                }
            }
            force += -self.vel * self.vel.length() * 1.2;
            // ---- integrate
            self.vel += force / MASS * DT;
            let inv_i = r * Mat3::from_diagonal(Vec3::ONE / INERTIA) * r.transpose();
            self.ang += inv_i * torque * DT;
            self.ang *= 1.0 - 0.4 * DT;
            self.vel = self.vel.clamp_length_max(40.0);
            self.ang = self.ang.clamp_length_max(8.0);
            self.pos += self.vel * DT;
            self.rot = (Quat::from_scaled_axis(self.ang * DT) * self.rot).normalize();
        }
        self.pull = if steps > 0 { pull / steps as f32 } else { self.pull };
        self.dirt = (self.dirt + mud * 0.01).clamp(0.05, 1.0);
        if !self.pos.is_finite() || self.pos.y < -60.0 {
            self.hitched = false;
            self.vel = Vec3::ZERO;
            self.ang = Vec3::ZERO;
            self.pos = veh.pos + Vec3::new(0.0, 2.0, 5.0);
            self.rot = Quat::IDENTITY;
        }
    }

    pub fn render(&self, m: &TrailerModels, out: &mut Vec<Dyn>) {
        let mat = Mat4::from_rotation_translation(self.rot, self.pos);
        let mut push = |model: usize, mm: Mat4, dirt: f32, kind: f32| {
            let mut inst = Instance::new(mm, [1.0, 1.0, 1.0, dirt]);
            inst.extra[3] = kind;
            out.push(Dyn { model, inst, center: self.pos, radius: 4.0 });
        };
        push(m.body, mat, self.dirt * 0.8, 0.0);
        for (i, a) in AXLE.iter().enumerate() {
            let local = *a + Vec3::Y * (self.comp[i].min(TRAVEL) - TRAVEL);
            let mut l = Mat4::from_translation(local);
            if a.z < 0.0 {
                l *= Mat4::from_rotation_y(std::f32::consts::PI) * Mat4::from_rotation_z(self.spin[i]);
            } else {
                l *= Mat4::from_rotation_z(-self.spin[i]);
            }
            push(m.wheel, mat * l, saturate(self.dirt * 1.5 + 0.1), 2.0);
        }
    }
}

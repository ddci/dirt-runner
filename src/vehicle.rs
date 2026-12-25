//! Vehicle dynamics for the 6x6 truck: 6-DOF rigid body, long-travel suspension, bristle tyre model
//! on deformable soil, diesel engine / clutch / gearbox / transfer case, open and locked
//! differentials, water, obstacles and crash damage.
use crate::render::Instance;
use crate::scene::{Dyn, VehicleModels};
use crate::terrain::{Surface, Terrain};
use crate::util::*;
use crate::vehicle_mesh::{GAUGE_RPM, GAUGE_SPEED, STEER_HUB};
use glam::{Mat3, Mat4, Quat, Vec2, Vec3};

pub const NW: usize = 6;
/// What differs between the vehicles one can drive. The simulation always runs three axles; a
/// two-axle vehicle has its third on top of its second (`axles[2] == axles[1]`), carrying half its load.
pub struct Spec {
    pub name: &'static str,
    pub axles: [f32; 3],
    pub track: f32,
    pub wheel_r: f32,
    pub wheel_w: f32,
    pub mass: f32,
    pub com: Vec3,
    pub inertia: Vec3,
    pub wheel_i: f32,
    pub t_max: f32,
    pub final_drive: f32,
    /// chassis points tested against the ground; the first `n_low` are the underside
    pub body_pts: &'static [(f32, f32, f32)],
    pub n_low: usize,
    /// spheres tested against trees, buildings and the world border
    pub sph: &'static [(f32, f32, f32, f32)],
    /// the outline trunks slide along: rear, front, half width
    pub outline: [f32; 3],
    pub eye: Vec3,
    pub lamps: [Vec3; 2],
    pub hook: Vec3,
    pub exhaust: Vec3,
    /// reach of the chase camera relative to the truck's
    pub size: f32,
    pub ch: Chassis,
}

/// Running gear and drive that differ between the old utility vehicles and a modern car.
pub struct Chassis {
    /// suspension travel down and up from rest, and how far the springs are pressed in at rest (m)
    pub droop: f32,
    pub bump: f32,
    pub defl: f32,
    pub damping: f32,
    /// anti-roll bars: force per metre of difference between left and right, front and rear (N/m)
    pub arb: [f32; 2],
    /// lateral acceleration the steering is limited to (m/s2), full lock and rate at the wheels (rad, rad/s)
    pub lat_acc: f32,
    pub lock: f32,
    pub steer_rate: f32,
    /// tyre grip relative to the truck's lugged tyres: on hard ground, on loose ground and mud
    pub grip: [f32; 2],
    /// air drag: half rho Cd A
    pub air: f32,
    /// how far the axle housings hang below the hubs
    pub housing: f32,
    pub intake: Vec3,
    /// the radiator is hit when a blow lands ahead of this
    pub nose: f32,
    pub bumper_cam: Vec3,
    pub cam_h: f32,
    /// a battery-electric rear drive with a generator instead of engine, clutch and gearbox
    pub electric: bool,
}
const HEAVY: Chassis = Chassis {
    droop: DROOP,
    bump: BUMP,
    defl: 0.125,
    damping: 0.6,
    arb: [0.0; 2],
    lat_acc: 3.5,
    lock: 0.58,
    steer_rate: 0.8,
    grip: [1.0, 1.0],
    air: 4.0,
    housing: 0.24,
    intake: Vec3::new(2.5, 1.5, 0.0),
    nose: 2.3,
    bumper_cam: Vec3::new(3.75, 1.0, 0.0),
    cam_h: 1.75,
    electric: false,
};

pub static SPECS: [Spec; 3] = [
    Spec {
        name: "6X6 TRUCK",
        axles: [2.30, -1.60, -2.95],
        track: 1.02,
        wheel_r: 0.64,
        wheel_w: 0.44,
        mass: 8500.0,
        com: Vec3::new(-0.1, 0.55, 0.0),
        inertia: Vec3::new(8200.0, 43000.0, 42000.0),
        wheel_i: 45.0,
        t_max: 900.0,
        final_drive: 8.21,
        body_pts: &BODY_PTS,
        n_low: 15,
        sph: &SPH,
        outline: [-4.0, 3.52, 1.29],
        eye: Vec3::new(0.30, 1.86, -0.52),
        lamps: [Vec3::new(3.22, 0.98, -0.80), Vec3::new(3.22, 0.98, 0.80)],
        hook: Vec3::new(3.52, 0.4, 0.0),
        exhaust: Vec3::new(-0.44, 2.72, 0.98),
        size: 1.0,
        ch: HEAVY,
    },
    Spec {
        name: "4X4 VAN",
        axles: [1.15, -1.15, -1.15],
        track: 0.72,
        wheel_r: 0.43,
        wheel_w: 0.27,
        mass: 2600.0,
        com: Vec3::new(0.05, 0.42, 0.0),
        inertia: Vec3::new(1500.0, 4600.0, 4300.0),
        wheel_i: 7.0,
        t_max: 430.0,
        final_drive: 3.9,
        body_pts: &VAN_PTS,
        n_low: 10,
        sph: &VAN_SPH,
        outline: [-2.25, 2.2, 0.98],
        eye: Vec3::new(1.0, 1.02, -0.42),
        lamps: [Vec3::new(2.14, 0.42, -0.62), Vec3::new(2.14, 0.42, 0.62)],
        hook: Vec3::new(2.26, 0.02, 0.0),
        exhaust: Vec3::new(-2.2, -0.1, 0.6),
        size: 0.66,
        ch: HEAVY,
    },
    // Mazda EZ-60 with range extender. Published: mass 2048 kg, wheelbase 2902 mm, track 1643/1652 mm,
    // 190 kW and 290 N m at the rear axle, 255/40 R21, 185 km/h, front/rear weight 50:50.
    // Estimated: centre of mass height, moments of inertia, springs, dampers, anti-roll bars, grip, air drag.
    Spec {
        name: "MAZDA EZ-60",
        axles: [1.451, -1.451, -1.451],
        track: 0.824,
        wheel_r: 0.3625,
        wheel_w: 0.255,
        mass: 2048.0,
        com: Vec3::new(0.0, 0.21, 0.0),
        inertia: Vec3::new(720.0, 3500.0, 3250.0),
        wheel_i: 2.0,
        t_max: 290.0,
        final_drive: EV_RATIO,
        body_pts: &EZ_PTS,
        n_low: 12,
        sph: &EZ_SPH,
        outline: [-2.42, 2.41, 0.95],
        eye: Vec3::new(0.02, 0.87, -0.385),
        lamps: [Vec3::new(2.1, 0.31, -0.74), Vec3::new(2.1, 0.31, 0.74)],
        hook: Vec3::new(2.42, -0.02, 0.0),
        exhaust: Vec3::new(-2.38, -0.14, 0.5),
        size: 0.6,
        ch: Chassis {
            droop: 0.115,
            bump: 0.085,
            defl: 0.115,
            damping: 0.75,
            arb: [18400.0, 9200.0],
            lat_acc: 8.5,
            lock: 0.60,
            steer_rate: 1.1,
            grip: [1.15, 0.8],
            air: 0.42,
            housing: 0.17,
            intake: Vec3::new(2.0, 0.55, 0.0),
            nose: 1.6,
            bumper_cam: Vec3::new(2.5, 0.35, 0.0),
            cam_h: 1.0,
            electric: true,
        },
    },
];
// ---- the electric drive (190 kW, 290 N m and 185 km/h, the 31.7 kWh battery and the 72 kW generator are
// published; the gear ratio is an estimate, set so that 0-100 km/h agrees with the published 7.9 s of the
// battery-only version)
const EV_RATIO: f32 = 10.5;
const EV_POWER: f32 = 190.0e3;
const EV_VMAX: f32 = 185.0 / 3.6;
const EV_BATTERY: f32 = 31.7 * 3.6e6;
const GEN_POWER: f32 = 72.0e3;
const EV_EFF: f32 = 0.9;
/// the most the motor takes back into the battery when slowing down (estimate)
const EV_REGEN: f32 = 90.0e3;

static CURRENT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
/// The vehicle being driven.
#[inline]
pub fn sp() -> &'static Spec {
    &SPECS[CURRENT.load(std::sync::atomic::Ordering::Relaxed)]
}
pub fn current() -> usize {
    CURRENT.load(std::sync::atomic::Ordering::Relaxed)
}
pub fn select(i: usize) {
    // (the car is only offered when its model file is there)
    let n = if crate::ez60::available() { SPECS.len() } else { 2 };
    CURRENT.store(i % n, std::sync::atomic::Ordering::Relaxed);
}
const VAN_PTS: [(f32, f32, f32); 22] = [
    (1.9, -0.12, 0.5), (1.9, -0.12, -0.5), (0.4, -0.14, 0.5), (0.4, -0.14, -0.5), (-0.5, -0.14, 0.5), (-0.5, -0.14, -0.5), (-1.9, -0.12, 0.5), (-1.9, -0.12, -0.5),
    (0.0, -0.16, 0.0), (2.15, -0.02, 0.0),
    (2.2, 0.0, 0.85), (2.2, 0.0, -0.85), (-2.25, 0.0, 0.85), (-2.25, 0.0, -0.85),
    (1.7, 1.6, 0.75), (1.7, 1.6, -0.75), (-1.9, 1.6, 0.75), (-1.9, 1.6, -0.75), (0.0, 1.63, 0.0),
    (2.1, 0.75, 0.9), (2.1, 0.75, -0.9), (-2.2, 0.8, 0.0),
];
const VAN_SPH: [(f32, f32, f32, f32); 8] = [
    (1.85, 0.25, 0.62, 0.34), (1.85, 0.25, -0.62, 0.34), (1.7, 1.0, 0.0, 0.5), (0.0, 0.7, 0.6, 0.38), (0.0, 0.7, -0.6, 0.38),
    (-1.85, 0.3, 0.62, 0.34), (-1.85, 0.3, -0.62, 0.34), (-1.8, 1.0, 0.0, 0.5),
];
const EZ_PTS: [(f32, f32, f32); 26] = [
    (1.0, -0.195, 0.45), (1.0, -0.195, -0.45), (0.0, -0.198, 0.5), (0.0, -0.198, -0.5), (-0.95, -0.195, 0.45), (-0.95, -0.195, -0.45),
    (0.2, -0.17, 0.86), (0.2, -0.17, -0.86), (-0.6, -0.17, 0.86), (-0.6, -0.17, -0.86), (1.9, -0.15, 0.0), (-1.8, -0.16, 0.0),
    (2.25, -0.1, 0.6), (2.25, -0.1, -0.6), (2.41, 0.05, 0.0), (-2.35, 0.02, 0.6), (-2.35, 0.02, -0.6),
    (0.1, 1.23, 0.5), (0.1, 1.23, -0.5), (-1.3, 1.22, 0.5), (-1.3, 1.22, -0.5), (0.9, 0.75, 0.75), (0.9, 0.75, -0.75), (-2.1, 0.85, 0.0),
    (0.0, 0.4, 0.95), (0.0, 0.4, -0.95),
];
const EZ_SPH: [(f32, f32, f32, f32); 11] = [
    (2.05, 0.2, 0.55, 0.3), (2.05, 0.2, -0.55, 0.3), (2.08, 0.25, 0.0, 0.33), (1.4, 0.35, 0.62, 0.32), (1.4, 0.35, -0.62, 0.32),
    (0.0, 0.45, 0.6, 0.35), (0.0, 0.45, -0.6, 0.35), (-1.4, 0.45, 0.6, 0.34), (-1.4, 0.45, -0.6, 0.34), (-2.05, 0.35, 0.5, 0.33), (-2.05, 0.35, -0.5, 0.33),
];
const G: f32 = 9.81;
const SUB_DT: f32 = 1.0 / 480.0;

const DROOP: f32 = 0.19;
const BUMP: f32 = 0.15;
const ENGINE_I: f32 = 1.5;
const IDLE: f32 = 550.0;
const REDLINE: f32 = 2300.0;
const HIGH_RANGE: f32 = 1.23;
const LOW_RANGE: f32 = 2.28;
const GEARS: [f32; 5] = [5.26, 2.90, 1.52, 1.0, 0.66];
const REVERSE: f32 = -5.48;
/// Nominal wheel load used to normalise soil sinkage.
const N_REF: f32 = 24000.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DriveMode {
    Low,
    Auto,
    High,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Controls {
    pub throttle: f32,
    pub brake: f32,
    /// -1 = full left, +1 = full right
    pub steer: f32,
    pub handbrake: bool,
}

/// A crash event in chassis coordinates.
#[derive(Clone, Copy, Debug)]
pub struct Impact {
    /// true for narrow obstacles (tree trunks, poles): a deeper, tighter dent
    pub pole: bool,
    pub point: Vec3,
    /// direction the bodywork is pushed in
    pub dir: Vec3,
    /// closing speed (m/s)
    pub severity: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Wheel {
    pub ax: f32,
    pub az: f32,
    pub spring_k: f32,
    pub damper_c: f32,
    pub x0: f32,
    pub comp: f32,
    pub omega: f32,
    pub angle: f32,
    pub steer: f32,
    pub bristle: Vec2,
    pub grounded: bool,
    pub load: f32,
    pub slip: f32,
    pub slip_lat: f32,
    pub contact: Vec3,
    pub normal: Vec3,
    pub fwd: Vec3,
    pub surface: Surface,
    pub water: f32,
    pub hub: Vec3,
    pub sink_acc: f32,
    pub wet: f32,
    pub stamp_pos: Vec3,
    /// crash damage: toe/camber error in radians
    pub bent: f32,
    /// how full of mud the tread is (0 = clean lugs, 1 = a slick of packed mud)
    pub clog: f32,
    /// rate at which packed mud is being thrown off the tread right now (for the particles)
    pub fling: f32,
}

pub struct Vehicle {
    pub pos: Vec3,
    pub rot: Quat,
    pub vel: Vec3,
    pub ang: Vec3,
    pub wheels: [Wheel; NW],
    pub engine_w: f32,
    pub gear: i32, // -1 R, 0 N, 1..5
    pub mode: DriveMode,
    pub diff_lock: bool,
    pub awd: bool,
    pub shift_timer: f32,
    pub clutch: f32,
    pub steer_angle: f32,
    pub throttle_out: f32,
    pub brake_out: f32,
    pub reversing: bool,
    pub dirt: f32,
    /// how fresh (wet) the mud on the bodywork is
    pub mud_wet: f32,
    /// seconds the air intake has spent under water
    pub flood: f32,
    /// how far up the truck has been wading (chassis y of the tide mark) and how wet that still is
    pub wade_y: f32,
    pub wade_wet: f32,
    /// debugging: tread clogging does not cost grip (DIRT_DBG contains 'k')
    no_clog: bool,
    pub acc: f32,
    pub headlights: bool,
    pub belly: f32,
    pub engine_load: f32,
    pub speed_fwd: f32,
    pub stuck_time: f32,
    /// an outside force on the chassis (the trailer pulling on the hitch) and where it acts
    pub ext_force: Vec3,
    pub ext_at: Vec3,
    pub winch: Option<Vec3>,
    pub winch_len: f32,
    pub odometer: f32,
    /// fragile box colliders (fences) hit this frame, with the push direction
    pub knocked: Vec<(usize, Vec3)>,
    /// hard knocks on walls that stand: (prop, point, wall normal, closing speed)
    pub wall_hits: Vec<(usize, Vec3, Vec3, f32)>,
    /// thin trees hit hard enough to be felled: collider index and push direction
    pub felled: Vec<(usize, Vec3)>,
    /// breakable props (barrels, wood piles, signs...) hit this frame: collider index and velocity
    pub broken: Vec<(usize, Vec3)>,
    // ---- damage
    pub impacts: Vec<Impact>,
    pub engine_health: f32,
    pub radiator_leak: f32,
    pub lamp_ok: [bool; 2],
    pub body_damage: f32,
    sph_contact: [bool; 16],
    tree_contact: Vec<u32>,
    pt_contact: [bool; 32],
    // ---- the electric car
    /// motor torque (N m), power drawn from (+) or fed to (-) the battery side (W)
    pub motor_t: f32,
    pub motor_w: f32,
    pub power: f32,
    /// battery charge 0..1
    pub soc: f32,
    /// generator output (W) and speed (rpm); it runs on for a moment before it stops
    pub gen_w: f32,
    pub gen_rpm: f32,
    gen_hold: f32,
    /// keep the generator off until the battery is low
    pub ev_first: bool,
    pub esp: bool,
    /// the stability or traction control is working right now (for the lamp in the dash)
    pub esp_act: f32,
}

/// The wheelbase the steering limit is worked out with (the van has always used the truck's).
fn steer_base() -> f32 {
    if sp().ch.electric { sp().axles[0] - sp().axles[1] } else { 2.3 + 2.275 }
}
fn rpm(w: f32) -> f32 {
    w * 60.0 / std::f32::consts::TAU
}
fn radps(r: f32) -> f32 {
    r * std::f32::consts::TAU / 60.0
}

fn engine_torque(rpm_v: f32, throttle: f32) -> f32 {
    // full-load curve of a big, slow-revving V8 diesel
    let pts = [(0.0, 0.6), (500.0, 0.8), (900.0, 0.95), (1400.0, 1.0), (1800.0, 0.97), (2100.0, 0.88), (2300.0, 0.75), (2550.0, 0.0)];
    let mut full = 0.0;
    for w in pts.windows(2) {
        if rpm_v <= w[1].0 {
            full = lerp(w[0].1, w[1].1, saturate((rpm_v - w[0].0) / (w[1].0 - w[0].0)));
            break;
        }
    }
    let friction = 0.04 + 0.1 * (rpm_v / REDLINE);
    sp().t_max * (full * throttle - friction * (1.0 - throttle * 0.7))
}

// Chassis points tested against the ground. The first N_LOW are the underside (belly).
static BODY_PTS: [(f32, f32, f32); 30] = [
    (3.1, 0.34, 0.45), (3.1, 0.34, -0.45), (1.2, 0.34, 0.45), (1.2, 0.34, -0.45), (-0.6, 0.34, 0.45), (-0.6, 0.34, -0.45), (-3.8, 0.34, 0.45), (-3.8, 0.34, -0.45),
    (3.5, 0.3, 1.2), (3.5, 0.3, -1.2), (3.5, 0.3, 0.0), (0.4, -0.07, 0.88), (0.4, -0.07, -0.88), (0.2, -0.02, 0.0), (2.3, 0.11, 0.0),
    (-4.0, 0.36, 0.9), (-4.0, 0.36, -0.9),
    (1.0, 2.34, 0.9), (1.0, 2.34, -0.9), (-0.2, 2.34, 0.9), (-0.2, 2.34, -0.9), (3.0, 1.43, 0.45), (3.0, 1.43, -0.45),
    (-3.95, 1.62, 1.22), (-3.95, 1.62, -1.22), (-1.15, 2.0, 1.2), (-1.15, 2.0, -1.2), (-0.44, 2.7, 0.98), (3.2, 0.72, 1.27), (3.2, 0.72, -1.27),
];
// Spheres tested against trees, buildings and the world border: (x, y, z, radius).
static SPH: [(f32, f32, f32, f32); 13] = [
    (3.35, 0.5, 1.02, 0.3), (3.35, 0.5, -1.02, 0.3), (3.4, 0.55, 0.0, 0.32), (2.9, 1.05, 0.0, 0.45),
    (2.3, 0.85, 1.02, 0.3), (2.3, 0.85, -1.02, 0.3), (0.5, 1.45, 0.75, 0.42), (0.5, 1.45, -0.75, 0.42),
    (-1.6, 1.2, 0.98, 0.32), (-1.6, 1.2, -0.98, 0.32), (-3.7, 1.2, 0.98, 0.32), (-3.7, 1.2, -0.98, 0.32), (-3.85, 0.8, 0.0, 0.36),
];

impl Vehicle {
    pub fn new(pos: Vec3, yaw: f32) -> Vehicle {
        let mut wheels = [Wheel::default(); NW];
        // order: FL, FR, ML, MR, RL, RR  (z < 0 is left)
        let bogie_c = (sp().axles[1] + sp().axles[2]) * 0.5;
        let front_share = (sp().com.x - bogie_c) / (sp().axles[0] - bogie_c);
        for i in 0..NW {
            let axle = i / 2;
            let front = axle == 0;
            let load = sp().mass * G * if front { front_share * 0.5 } else { (1.0 - front_share) * 0.25 };
            let defl = sp().ch.defl;
            let k = load / defl;
            wheels[i] = Wheel {
                ax: sp().axles[axle],
                az: if i % 2 == 0 { -sp().track } else { sp().track },
                spring_k: k,
                damper_c: sp().ch.damping * (k * load / G).sqrt(),
                x0: sp().ch.droop - defl,
                comp: sp().ch.droop,
                clog: 0.0,
                fling: 0.0,
                normal: Vec3::Y,
                fwd: Vec3::X,
                ..Default::default()
            };
        }
        Vehicle {
            pos,
            rot: Quat::from_rotation_y(yaw),
            vel: Vec3::ZERO,
            ang: Vec3::ZERO,
            wheels,
            engine_w: radps(IDLE),
            gear: 1,
            mode: DriveMode::Auto,
            diff_lock: false,
            awd: false,
            shift_timer: 0.0,
            clutch: 0.0,
            steer_angle: 0.0,
            throttle_out: 0.0,
            brake_out: 0.0,
            reversing: false,
            dirt: 0.15,
            mud_wet: 0.0,
            flood: 0.0,
            wade_y: -5.0,
            wade_wet: 0.0,
            no_clog: std::env::var("DIRT_DBG").map_or(false, |v| v.contains('k')),
            acc: 0.0,
            headlights: false,
            belly: 0.0,
            engine_load: 0.0,
            speed_fwd: 0.0,
            stuck_time: 0.0,
            ext_force: Vec3::ZERO,
            ext_at: Vec3::ZERO,
            winch: None,
            winch_len: 0.0,
            odometer: 0.0,
            knocked: Vec::new(),
            wall_hits: Vec::new(),
            felled: Vec::new(),
            broken: Vec::new(),
            impacts: Vec::new(),
            engine_health: 1.0,
            radiator_leak: 0.0,
            lamp_ok: [true; 2],
            body_damage: 0.0,
            sph_contact: [false; 16],
            tree_contact: Vec::new(),
            pt_contact: [false; 32],
            motor_t: 0.0,
            motor_w: 0.0,
            power: 0.0,
            soc: 0.7,
            gen_w: 0.0,
            gen_rpm: 0.0,
            gen_hold: 0.0,
            ev_first: false,
            esp: true,
            esp_act: 0.0,
        }
    }

    pub fn rpm(&self) -> f32 {
        if sp().ch.electric {
            return self.gen_rpm;
        }
        rpm(self.engine_w)
    }
    pub fn forward(&self) -> Vec3 {
        self.rot * Vec3::X
    }
    pub fn up(&self) -> Vec3 {
        self.rot * Vec3::Y
    }
    pub fn right(&self) -> Vec3 {
        self.rot * Vec3::Z
    }
    /// World position of a point given in chassis coordinates.
    pub fn chassis_point(&self, p: Vec3) -> Vec3 {
        self.pos + self.rot * (p - sp().com)
    }
    pub fn chassis_matrix(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.rot, self.chassis_point(Vec3::ZERO))
    }
    pub fn point_vel(&self, p: Vec3) -> Vec3 {
        self.vel + self.ang.cross(p - self.pos)
    }
    pub fn speed_kmh(&self) -> f32 {
        self.vel.dot(self.forward()) * 3.6
    }
    pub fn hook(&self) -> Vec3 {
        self.chassis_point(sp().hook)
    }
    pub fn exhaust(&self) -> Vec3 {
        self.chassis_point(sp().exhaust)
    }
    pub fn gear_label(&self) -> String {
        if sp().ch.electric {
            return if self.reversing { "R" } else { "D" }.into();
        }
        let g = match self.gear {
            -1 => "R".to_string(),
            0 => "N".to_string(),
            n => n.to_string(),
        };
        match (self.mode, self.gear) {
            (_, -1) => "R".into(),
            (DriveMode::Low, _) => format!("L{g}"),
            (DriveMode::High, _) => format!("H{g}"),
            (DriveMode::Auto, _) => format!("A{g}"),
        }
    }
    fn range(&self) -> f32 {
        if self.mode == DriveMode::Low {
            LOW_RANGE
        } else {
            HIGH_RANGE
        }
    }
    fn total_ratio(&self) -> f32 {
        let g = match self.gear {
            -1 => REVERSE,
            0 => 0.0,
            n => GEARS[(n - 1) as usize],
        };
        g * sp().final_drive * self.range()
    }

    fn clear_motion(&mut self) {
        self.vel = Vec3::ZERO;
        self.ang = Vec3::ZERO;
        for w in &mut self.wheels {
            w.omega = 0.0;
            w.bristle = Vec2::ZERO;
        }
    }
    pub fn reset_upright(&mut self, terrain: &Terrain) {
        let f = self.forward();
        let yaw = (-f.z).atan2(f.x);
        let g = terrain.solid(self.pos.x, self.pos.z).0;
        let w = terrain.water(self.pos.x, self.pos.z).unwrap_or(-1e9);
        self.pos.y = g.max(w - 0.3) + 1.5;
        self.rot = Quat::from_rotation_y(yaw);
        self.clear_motion();
    }
    pub fn teleport(&mut self, pos: Vec3, yaw: f32) {
        self.pos = pos;
        self.rot = Quat::from_rotation_y(yaw);
        self.clear_motion();
    }
    pub fn repair(&mut self) {
        self.engine_health = 1.0;
        self.flood = 0.0;
        self.radiator_leak = 0.0;
        self.lamp_ok = [true; 2];
        self.body_damage = 0.0;
        for w in &mut self.wheels {
            w.bent = 0.0;
        }
    }

    /// Mechanical consequences of a crash (the visual deformation is applied by the scene).
    pub fn apply_impact(&mut self, imp: &Impact) {
        let s = imp.severity;
        self.body_damage = (self.body_damage + s * 0.02).min(1.0);
        if imp.point.x > sp().ch.nose && imp.point.y < 1.6 && s > 3.0 {
            // radiator and engine live behind the grille
            self.radiator_leak = (self.radiator_leak + (s - 3.0) * 0.09).min(1.0);
            self.engine_health = (self.engine_health - (s - 3.0) * 0.045).max(0.12);
        }
        for k in 0..2 {
            if self.lamp_ok[k] && (imp.point - sp().lamps[k]).length() < 0.75 && s > 2.2 {
                self.lamp_ok[k] = false;
            }
        }
        if s > 3.5 {
            for w in &mut self.wheels {
                let d = (Vec3::new(w.ax, 0.2, w.az) - imp.point).length();
                if d < 1.25 {
                    w.bent = (w.bent + (s - 3.5) * 0.012 * w.az.signum()).clamp(-0.14, 0.14);
                }
            }
        }
    }

    /// Advance the simulation by `dt` seconds (internally sub-stepped).
    pub fn update(&mut self, dt: f32, input: &Controls, terrain: &mut Terrain) {
        self.impacts.clear();
        self.acc += dt.min(0.05);
        let fwd_speed = self.vel.dot(self.forward());
        // ---- driver logic: W/S semantics with automatic reverse
        let (mut thr, mut brk) = (input.throttle, input.brake);
        if self.reversing {
            std::mem::swap(&mut thr, &mut brk);
            if input.throttle > 0.1 && fwd_speed > -0.6 {
                self.reversing = false;
                self.gear = 1;
            }
        } else if input.brake > 0.1 && fwd_speed < 0.6 && input.throttle < 0.1 {
            self.reversing = true;
            self.gear = -1;
        }
        if self.reversing {
            self.gear = -1;
        } else if self.gear < 1 {
            self.gear = 1;
        }
        self.throttle_out = thr;
        self.brake_out = brk;
        // steering: speed sensitive, rate limited (heavy truck: slow rack)
        // the faster the truck goes the less lock is applied: lateral acceleration stays below ~0.36 g
        let max_steer = (steer_base() * sp().ch.lat_acc / (fwd_speed * fwd_speed).max(1.0)).atan().min(sp().ch.lock);
        let target = -input.steer * max_steer;
        let rate = if input.steer.abs() > 0.01 { sp().ch.steer_rate } else { sp().ch.steer_rate * 1.6 };
        let d = (target - self.steer_angle).clamp(-rate * dt, rate * dt);
        self.steer_angle += d;

        let mut sink_frame = [0.0f32; NW];
        while self.acc >= SUB_DT {
            self.acc -= SUB_DT;
            self.substep(SUB_DT, input, terrain, &mut sink_frame);
        }
        self.speed_fwd = self.vel.dot(self.forward());
        self.odometer += self.speed_fwd.abs() * dt;
        // ---- terrain deformation (once per frame)
        for i in 0..NW {
            let w = self.wheels[i];
            if !w.grounded || w.surface.rigid {
                continue;
            }
            let f2 = Vec2::new(w.fwd.x, w.fwd.z).normalize_or_zero();
            if f2 == Vec2::ZERO {
                continue;
            }
            let soft = w.surface.softness();
            let tread = lerp(0.007, 0.024, saturate(soft * 2.0 + w.surface.grass * 0.3 + w.surface.wet * 0.2));
            let push = (sink_frame[i] + w.sink_acc.min(0.03)).min(0.05);
            let hub = w.hub;
            // only print when the wheel has rolled on or is actively sinking (no creeping when parked);
            // a two-axle vehicle's third pair runs in the tracks of the second and leaves none of its own
            if (i >= 4 && sp().axles[2] == sp().axles[1]) || (hub - w.stamp_pos).length() < 0.03 && push < 0.0004 && thr < 0.1 {
                continue;
            }
            let tread = tread * (1.0 - saturate(w.slip.abs() / 1.2));
            self.wheels[i].stamp_pos = hub;
            let plow_dir = if self.speed_fwd.abs() > 0.3 {
                self.speed_fwd.signum()
            } else if thr > 0.1 {
                if self.reversing {
                    -1.0
                } else {
                    1.0
                }
            } else {
                0.0
            };
            let _ = terrain.stamp_wheel(hub, f2, sp().wheel_r, sp().wheel_w, push, w.angle * sp().wheel_r, tread, plow_dir);
            // sloppy mud does not stand in a vertical wall: it slides back in behind the tyre
            let sloppy = w.surface.mud * (0.35 + 0.65 * w.surface.wet);
            if sloppy > 0.25 {
                let back = f2 * if plow_dir != 0.0 { -plow_dir * 0.55 } else { 0.0 };
                terrain.slump(hub.x + back.x, hub.z + back.y, 0.8, sloppy);
            }
        }
        // dirt build-up / washing
        let mut mud_contact = 0.0;
        let mut wash = 0.0;
        for w in &self.wheels {
            if w.grounded {
                mud_contact += w.surface.mud * (0.25 + w.slip.abs().min(6.0) * 0.5 + self.speed_fwd.abs() * 0.08) * (0.3 + w.surface.wet);
            }
            wash += saturate(w.water / 0.5);
        }
        self.dirt = (self.dirt + mud_contact * 0.008 * dt - wash * 0.02 * dt * self.speed_fwd.abs().min(3.0)).clamp(0.05, 1.0);
        // fresh mud glistens; it dries to a pale crust in a minute or two
        self.mud_wet = (self.mud_wet + mud_contact * 0.06 * dt + wash * 0.3 * dt - dt / 80.0).clamp(0.0, 1.0);
        // ---- mud packing into the tread
        for w in self.wheels.iter_mut() {
            let vs = (w.omega * sp().wheel_r).abs();
            let mut gain = 0.0;
            if w.grounded && !w.surface.rigid {
                let s = &w.surface;
                let sticky = saturate(s.mud * (0.55 + 0.45 * s.wet) + (s.dirt * 0.35 + s.grass * 0.15) * s.wet * saturate(s.sunk * 25.0));
                gain = sticky * (0.12 + vs.min(1.5) * 0.3);
            }
            // a fast-spinning wheel throws the mud off, water rinses it out, firm ground wears it away
            let cf = (vs - 2.2).max(0.0).powi(2) * 0.045;
            let wear = if w.grounded { (1.0 - saturate(w.surface.mud * 1.5)) * vs.min(8.0) * 0.02 } else { 0.0 };
            let rinse = saturate(w.water / 0.4) * (0.4 + vs * 0.3);
            w.fling = w.clog * cf.min(6.0);
            w.clog = (w.clog + (gain * (1.0 - w.clog) - w.clog * (cf + wear + rinse).min(6.0)) * dt).clamp(0.0, 1.0);
        }
        // ---- the tide mark: everything below the water is rinsed dark and shiny, and dries slowly
        let mut line = -5.0f32;
        for w in &self.wheels {
            if w.water > 0.04 {
                let surf = Vec3::new(w.hub.x, w.hub.y - sp().wheel_r + w.water, w.hub.z);
                line = line.max((self.rot.inverse() * (surf - self.pos)).y + sp().com.y);
            }
        }
        if line > -4.0 {
            // the bow wave rides a little higher than the still water
            let line = line + 0.03 + self.speed_fwd.abs().min(4.0) * 0.03;
            self.wade_y = if self.wade_wet > 0.25 { self.wade_y.max(line) } else { line };
            self.wade_wet = 1.0;
        } else {
            self.wade_wet = (self.wade_wet - dt / 55.0).max(0.0);
        }
        // ---- wading too deep: water gets into the intake and the engine suffers
        let intake = self.chassis_point(sp().ch.intake);
        if terrain.water(intake.x, intake.z).map_or(false, |wl| wl > intake.y) {
            self.flood += dt;
            if self.flood > 0.8 {
                self.engine_health = (self.engine_health - 0.14 * dt).max(0.06);
            }
        } else {
            self.flood = (self.flood - dt * 0.5).max(0.0);
        }
        if thr > 0.5 && self.speed_fwd.abs() < 0.35 {
            self.stuck_time += dt;
        } else {
            self.stuck_time = (self.stuck_time - dt * 2.0).max(0.0);
        }
        // crash consequences
        let imps: Vec<Impact> = self.impacts.clone();
        for imp in &imps {
            self.apply_impact(imp);
        }
        // a leaking radiator slowly cooks the engine under load
        if self.radiator_leak > 0.3 {
            self.engine_health = (self.engine_health - self.radiator_leak * self.engine_load * 0.004 * dt).max(0.12);
        }
    }

    fn substep(&mut self, dt: f32, input: &Controls, terrain: &mut Terrain, sink_frame: &mut [f32; NW]) {
        let rot_m = Mat3::from_quat(self.rot);
        let (fwd, up, right) = (rot_m.x_axis, rot_m.y_axis, rot_m.z_axis);
        let mut force = Vec3::new(0.0, -sp().mass * G, 0.0) + self.ext_force;
        let mut torque = (self.ext_at - self.pos).cross(self.ext_force);
        let add_force = |f: Vec3, at: Vec3, pos: Vec3, force: &mut Vec3, torque: &mut Vec3| {
            *force += f;
            *torque += (at - pos).cross(f);
        };
        let pos = self.pos;

        // ------------------------------------------------------------ wheels
        let bogie_c = (sp().axles[1] + sp().axles[2]) * 0.5;
        let l = sp().axles[0] - bogie_c;
        let tan_d = self.steer_angle.tan();
        let mut long_force = [0.0f32; NW];
        let mut rr_torque = [0.0f32; NW];
        let (droop, x_max) = (sp().ch.droop, sp().ch.droop + sp().ch.bump);
        let comps = self.wheels.map(|w| w.comp);
        for i in 0..NW {
            let mut w = self.wheels[i];
            // steer: positive yaw turns left; the left wheel is the inner one in a left turn
            w.steer = if i < 2 {
                let inner = if w.az < 0.0 { 1.0 } else { -1.0 };
                (l * tan_d / (l - inner * sp().track * tan_d)).atan() + w.bent
            } else {
                w.bent * 0.5
            };
            let (ss, cs) = w.steer.sin_cos();
            let wf = fwd * cs - right * ss; // rolling direction
            let wa = right * cs + fwd * ss; // axle direction (to the right)
            let attach = pos + rot_m * (Vec3::new(w.ax, -droop, w.az) - sp().com);
            // --- find suspension compression from a fan of contact samples
            const ANG: [f32; 9] = [-1.05, -0.7, -0.38, -0.14, 0.0, 0.14, 0.38, 0.7, 1.05];
            const LAT: [f32; 3] = [-0.14, 0.0, 0.14];
            let mut x = w.comp;
            let mut best = -1e9f32;
            let mut xs = [[0.0f32; 3]; 9];
            let uy = up.y.max(0.25);
            for iter in 0..2 {
                best = -1e9;
                for (a, ang) in ANG.iter().enumerate() {
                    let (sa, ca) = ang.sin_cos();
                    for (b, lat) in LAT.iter().enumerate() {
                        let r = (wf * sa - up * ca) * sp().wheel_r + wa * *lat;
                        let p0 = attach + r;
                        let px = p0 + up * if iter == 0 { w.comp } else { x };
                        let (g, _) = terrain.support(px.x, px.z);
                        let xj = (g - p0.y) / uy;
                        xs[a][b] = xj;
                        if xj > best {
                            best = xj;
                        }
                    }
                }
                x = best.clamp(0.0, x_max);
            }
            let prev = w.comp;
            let grounded = best > 0.0;
            w.grounded = grounded;
            let hub = attach + up * x;
            w.hub = hub;
            w.load = 0.0;
            w.slip = 0.0;
            w.slip_lat = 0.0;
            let wl = terrain.water(hub.x, hub.z);
            w.water = wl.map_or(0.0, |h| (h - (hub.y - sp().wheel_r)).clamp(0.0, 2.0 * sp().wheel_r));
            if w.water > 0.02 {
                w.wet = 1.0;
            } else {
                w.wet = (w.wet - dt * 0.05).max(0.0);
            }
            if grounded {
                // soft-max weighted contact point and in-plane normal
                let mut wsum = 0.0;
                let mut cp = Vec3::ZERO;
                let mut n_plane = Vec3::ZERO;
                for (a, ang) in ANG.iter().enumerate() {
                    let (sa, ca) = ang.sin_cos();
                    for (b, lat) in LAT.iter().enumerate() {
                        let wgt = (xs[a][b] - (best - 0.035)).max(0.0);
                        if wgt <= 0.0 {
                            continue;
                        }
                        let wgt = wgt * wgt;
                        let r = (wf * sa - up * ca) * sp().wheel_r + wa * *lat;
                        cp += (hub + r) * wgt;
                        n_plane += (up * ca - wf * sa) * wgt;
                        wsum += wgt;
                    }
                }
                let cp = cp / wsum;
                let n_plane = (n_plane / wsum).normalize_or(up);
                // sideways tilt of the ground (rut walls) from the terrain normal
                let nt = terrain.normal(cp.x, cp.z, 0.16);
                let nl = nt.dot(wa).clamp(-0.55, 0.55);
                let n = (n_plane * (1.0 - nl * nl).sqrt() + wa * nl).normalize();
                w.contact = cp;
                w.normal = n;
                let surf = terrain.surface(cp.x, cp.z);
                w.surface = surf;
                let soft = surf.softness();
                // --- suspension force
                let xdot = ((x - prev) / dt).clamp(-6.0, 6.0);
                let mut fs = w.spring_k * (x - w.x0).max(0.0) + w.damper_c * xdot * if xdot < 0.0 { 1.3 } else { 0.8 };
                // the anti-roll bar leans on the more compressed side (the rear one is shared by two pairs)
                fs += sp().ch.arb[(i > 1) as usize] * if i > 1 { 0.5 } else { 1.0 } * (x - comps[i ^ 1]);
                let over = (x - (x_max - 0.04)).max(0.0);
                fs += over * over * 1.4e7;
                let hard_pen = (best - x_max).max(0.0) * uy;
                fs += hard_pen * 1.6e6 + if hard_pen > 0.0 { -self.point_vel(cp).dot(n).min(0.0) * 7.0e4 } else { 0.0 };
                let fs = fs.max(0.0);
                let nload = (fs / n.dot(up).max(0.45)).min(sp().mass * G * 3.0);
                w.load = nload;
                // --- tyre forces (bristle model)
                let vp = self.point_vel(cp);
                let ft = (wf - n * wf.dot(n)).normalize_or(wf);
                let lt = ft.cross(n);
                w.fwd = ft;
                let v_long = vp.dot(ft);
                let v_lat = vp.dot(lt);
                let roll = w.omega * sp().wheel_r;
                let s = Vec2::new(v_long - roll, v_lat);
                let sigma0 = lerp(30.0, 6.0, soft);
                let relax = lerp(0.28, 0.36, soft);
                let lam = roll.abs().max(v_long.abs()) / relax;
                w.bristle += (s - w.bristle * lam) * dt;
                let slip_speed = s.length();
                let mut mu = surf.mu();
                mu *= 1.0 - 0.12 * smoothstep(0.6, 4.0, slip_speed) * (1.0 - soft);
                mu *= 1.0 + 0.22 * soft * saturate(slip_speed / 3.0);
                mu *= 1.0 - 0.18 * w.wet * (1.0 - surf.mud);
                mu *= lerp(sp().ch.grip[0], sp().ch.grip[1], if surf.rigid { 0.0 } else { saturate(surf.mud + surf.grass * 0.7 + surf.forest * 0.6 + surf.dirt * 0.45) });
                // lugs packed with mud cannot bite
                if !self.no_clog {
                    mu *= 1.0 - w.clog * (0.16 * soft + 0.05);
                }
                let sigma1 = 0.9 / (1.0 + slip_speed * 0.6);
                let mut f = -(w.bristle * sigma0 + s * sigma1) * nload;
                let fmax = mu * nload;
                let fl = f.length();
                if fl > fmax {
                    f *= fmax / fl;
                    let bl = w.bristle.length();
                    let bmax = mu / sigma0;
                    if bl > bmax {
                        w.bristle *= bmax / bl;
                    }
                }
                w.slip = -s.x;
                w.slip_lat = s.y;
                long_force[i] = f.x;
                let f_world = n * nload + ft * f.x + lt * f.y;
                add_force(f_world, cp, pos, &mut force, &mut torque);
                // --- rolling resistance: grows with softness and rut depth
                let depth = surf.sunk.clamp(0.0, 0.6);
                let crr = 0.016 + soft * 0.085 + depth * 0.42 * saturate(surf.mud * 1.5) + surf.grass * 0.012 + w.water.min(0.5) * 0.06 + w.bent.abs() * 0.3;
                rr_torque[i] = crr * nload * sp().wheel_r;
                // --- sinkage: soil yields at once under the tyre load, wheel slip digs further
                let room = (surf.max_sink - surf.sunk).max(0.0);
                if room > 0.0 {
                    let planing = 1.0 - 0.3 * saturate(v_long.abs() / 9.0);
                    let static_target = surf.max_sink * (0.24 + 0.22 * soft) * saturate(nload / N_REF) * planing;
                    w.sink_acc = (static_target - surf.sunk).max(0.0);
                    let dig = (w.slip.abs() - 0.25).max(0.0) * (0.003 + 0.022 * soft);
                    sink_frame[i] += dig.min(0.3) * dt;
                } else {
                    w.sink_acc = 0.0;
                }
            } else {
                w.bristle = Vec2::ZERO;
                w.fwd = wf;
                w.sink_acc = 0.0;
            }
            w.comp = x;
            if w.water > 0.0 {
                let frac = saturate(w.water / (2.0 * sp().wheel_r));
                let flow = terrain.world.flow_at(hub.x, hub.z);
                let rel = self.point_vel(hub) - Vec3::new(flow.x, 0.0, flow.y);
                let drag = -rel * rel.length() * 260.0 * frac;
                add_force(drag + Vec3::Y * 4200.0 * frac, hub, pos, &mut force, &mut torque);
            }
            self.wheels[i] = w;
        }

        // ------------------------------------------------------------ chassis contact points
        let mut belly = 0.0f32;
        let mut new_impacts: Vec<Impact> = Vec::new();
        for (k, (x, y, z)) in sp().body_pts.iter().enumerate() {
            let local = Vec3::new(*x, *y, *z);
            let p = pos + rot_m * (local - sp().com);
            let hit = self.contact_point(p, 6.0e5, &mut force, &mut torque, &mut belly, terrain, k < sp().n_low);
            if let Some((n, vn)) = hit {
                if !self.pt_contact[k] && vn < -2.2 {
                    new_impacts.push(Impact { pole: false, point: local, dir: rot_m.transpose() * n, severity: -vn * if k < sp().n_low { 0.5 } else { 0.9 } });
                }
                self.pt_contact[k] = true;
            } else {
                self.pt_contact[k] = false;
            }
        }
        // axle housings (they follow the wheels)
        for a in 0..3 {
            let (wl, wr) = (self.wheels[a * 2], self.wheels[a * 2 + 1]);
            let c = (wl.hub + wr.hub) * 0.5 + right * 0.12;
            self.contact_point(c - up * sp().ch.housing, 6.0e5, &mut force, &mut torque, &mut belly, terrain, true);
            self.contact_point(wl.hub + right * 0.45 - up * 0.08, 4.5e5, &mut force, &mut torque, &mut belly, terrain, true);
            self.contact_point(wr.hub - right * 0.45 - up * 0.08, 4.5e5, &mut force, &mut torque, &mut belly, terrain, true);
        }
        self.belly = lerp(self.belly, belly, 0.02);

        // ------------------------------------------------------------ obstacles: trees, buildings, world border
        for (si, (x, y, z, r)) in sp().sph.iter().enumerate() {
            let (x, y, z, r) = (*x, *y, *z, *r);
            let local = Vec3::new(x, y, z);
            let c = pos + rot_m * (local - sp().com);
            let cv = self.point_vel(c);
            let mut push = Vec3::ZERO;
            for (bi, bx) in terrain.world.boxes.iter().enumerate() {
                if bx.half.x <= 0.0 {
                    continue;
                }
                let d = c - bx.center;
                if d.length_squared() > (bx.half.length() + r + 0.5).powi(2) {
                    continue;
                }
                let (s, co) = bx.yaw.sin_cos();
                let lx = d.x * co - d.z * s;
                let lz = d.x * s + d.z * co;
                let q = Vec3::new(lx.clamp(-bx.half.x, bx.half.x), d.y.clamp(-bx.half.y, bx.half.y), lz.clamp(-bx.half.z, bx.half.z));
                let diff = Vec3::new(lx, d.y, lz) - q;
                let dist = diff.length();
                if dist < r {
                    let nl = if dist > 1e-4 {
                        diff / dist
                    } else if bx.half.x - lx.abs() < bx.half.z - lz.abs() {
                        Vec3::new(lx.signum(), 0.0, 0.0)
                    } else {
                        Vec3::new(0.0, 0.0, lz.signum())
                    };
                    let nw = Vec3::new(nl.x * co + nl.z * s, nl.y, -nl.x * s + nl.z * co);
                    // A fence gives way to anything that leans on it with some speed, and then it is
                    // broken; what merely touches it is held back like by any wall. Nothing passes through
                    // one that is still standing.
                    if bx.fragile && (cv.dot(nw) < -0.45 || cv.length() > 1.4) {
                        self.knocked.push((bi, cv));
                        push += nw * (r - dist) * 0.2;
                        continue;
                    }
                    // plank sheds and polytunnels stop a slow truck but not a fast one
                    let kind = terrain.world.props[bx.prop].kind;
                    if matches!(kind, crate::world::PropKind::Shed | crate::world::PropKind::Greenhouse) && cv.dot(nw) < -2.6 {
                        // one blow per wall, however many points of the truck go through it
                        if !self.knocked.iter().any(|k| k.0 == bi) {
                            self.knocked.push((bi, cv));
                            new_impacts.push(Impact { pole: false, point: local - rot_m.transpose() * nw * r, dir: rot_m.transpose() * nw, severity: -cv.dot(nw) * 0.6 });
                        }
                        continue;
                    }
                    // ... and so do concrete fence panels, kiosks, garages, signs: each at its own speed
                    if let Some((_, at)) = crate::debris::breakable(&terrain.world.props[bx.prop]) {
                        if cv.dot(nw) < -at {
                            if !self.knocked.iter().any(|k| k.0 == bi) {
                                self.knocked.push((bi, cv));
                                new_impacts.push(Impact { pole: false, point: local - rot_m.transpose() * nw * r, dir: rot_m.transpose() * nw, severity: -cv.dot(nw) * 0.7 });
                            }
                            continue;
                        }
                    }
                    if cv.dot(nw) < -2.2 && self.wall_hits.len() < 6 && !self.wall_hits.iter().any(|h| h.0 == bx.prop) {
                        self.wall_hits.push((bx.prop, c - nw * r, nw, -cv.dot(nw)));
                    }
                    push += nw * (r - dist);
                }
            }
            for (axis, v) in [(Vec3::X, c.x), (Vec3::Z, c.z)] {
                let lim = 186.0;
                if v.abs() > lim {
                    push += -axis * v.signum() * (v.abs() - lim) * 0.5;
                }
            }
            if push != Vec3::ZERO {
                let pen = push.length();
                let n = push / pen;
                let vn = cv.dot(n);
                // crash event on first contact
                // (no depth test here: at 480 Hz the first touch is only millimetres deep)
                if !self.sph_contact[si] && vn < -1.2 {
                    new_impacts.push(Impact { pole: false, point: local - rot_m.transpose() * n * r, dir: rot_m.transpose() * n, severity: -vn });
                }
                self.sph_contact[si] = true;
                // a crash is plastic: the wall stops the truck but hardly throws it back
                let spring = 1.5e6 * pen.min(0.4) * if vn > 0.0 { 0.12 } else { 1.0 };
                let fnorm = (spring - 1.6e5 * vn.min(0.0)).max(0.0);
                let vt = cv - n * vn;
                let f = n * fnorm - vt / (vt.length() + 0.3) * 0.45 * fnorm;
                add_force(f, c, pos, &mut force, &mut torque);
            } else {
                self.sph_contact[si] = false;
            }
        }
        // ---- trees and poles against the body outline. The outline is one smooth rectangle, so a
        // trunk slides along the flank instead of hooking between separate collision shapes.
        {
            let [x0, x1, hz] = sp().outline;
            let origin = self.chassis_point(Vec3::ZERO);
            let fh = Vec3::new(fwd.x, 0.0, fwd.z).normalize_or(Vec3::X);
            let rh = Vec3::new(-fh.z, 0.0, fh.x);
            let mut now: Vec<u32> = Vec::new();
            let mut hits: Vec<(usize, Vec3, Vec3, f32, f32, bool)> = Vec::new();
            let mut broke: Vec<usize> = Vec::new();
            for probe in [origin + fh * 1.6, origin - fh * 2.0] {
                terrain.world.cyls_near_idx(probe.x, probe.z, |ci, cy| {
                    if cy.r <= 0.0 || (cy.top < origin.y + 0.25 && !cy.breakable) || hits.iter().any(|h| h.0 == ci) {
                        return;
                    }
                    let d = Vec3::new(cy.x - origin.x, 0.0, cy.z - origin.z);
                    let (lx, lz) = (d.dot(fh), d.dot(rh));
                    let (qx, qz) = (lx.clamp(x0, x1), lz.clamp(-hz, hz));
                    let (dx, dz) = (lx - qx, lz - qz);
                    let dist = (dx * dx + dz * dz).sqrt();
                    let (pen, nl) = if dist > 1e-4 {
                        (cy.r - dist, Vec2::new(-dx / dist, -dz / dist))
                    } else {
                        // trunk centre inside the outline: push out through the nearest side
                        let ex = (lx - x0).min(x1 - lx);
                        let ez = hz - lz.abs();
                        if ex < ez {
                            (ex + cy.r, Vec2::new(if lx - x0 < x1 - lx { 1.0 } else { -1.0 }, 0.0))
                        } else {
                            (ez + cy.r, Vec2::new(0.0, -lz.signum()))
                        }
                    };
                    if pen > 0.0 && cy.breakable {
                        broke.push(ci);
                    } else if pen > 0.0 {
                        let n = fh * nl.x + rh * nl.y;
                        let at = Vec3::new(origin.x + fh.x * qx + rh.x * qz, pos.y, origin.z + fh.z * qx + rh.z * qz);
                        hits.push((ci, n, at, pen, cy.r, cy.tree != u32::MAX && cy.top > origin.y + 2.0));
                    }
                });
            }
            for ci in broke {
                self.broken.push((ci, self.vel));
            }
            for (ci, n, at, pen, r, is_tree) in hits {
                let cv = self.point_vel(at);
                let vn = cv.dot(n);
                let fresh = !self.tree_contact.contains(&(ci as u32));
                now.push(ci as u32);
                let local = rot_m.transpose() * (at - pos) + sp().com;
                let local = Vec3::new(local.x, 1.0, local.z);
                // slender trunks snap under a heavy truck; thick ones stop it dead
                if is_tree && r < 0.185 && -vn > 2.2 {
                    self.felled.push((ci, cv));
                    if fresh {
                        new_impacts.push(Impact { pole: true, point: local, dir: rot_m.transpose() * n, severity: -vn * 0.45 });
                    }
                    add_force(n * (sp().mass * (-vn) * 0.12 / dt).min(4.0e5), at, pos, &mut force, &mut torque);
                    continue;
                }
                // wooden poles and lamp posts stop a slow truck but snap off at the foot under a fast one
                let cyl = terrain.world.cyls[ci];
                let snaps = cyl.prop != u32::MAX && matches!(terrain.world.props[cyl.prop as usize].kind, crate::world::PropKind::Pole | crate::world::PropKind::LampPost);
                // (and signs, notice boards, swings and the like go down at a walking pace)
                let gives = cyl.prop != u32::MAX && crate::debris::breakable(&terrain.world.props[cyl.prop as usize]).map_or(false, |b| -vn > b.1);
                if (snaps && -vn > 3.6) || gives {
                    self.broken.push((ci, cv));
                    if fresh {
                        new_impacts.push(Impact { pole: true, point: local, dir: rot_m.transpose() * n, severity: -vn * 0.7 });
                    }
                    add_force(n * (sp().mass * (-vn) * 0.25 / dt).min(7.0e5), at, pos, &mut force, &mut torque);
                    continue;
                }
                if fresh && vn < -1.0 {
                    new_impacts.push(Impact { pole: true, point: local, dir: rot_m.transpose() * n, severity: -vn });
                }
                let spring = 1.6e6 * pen.min(0.4) * if vn > 0.0 { 0.12 } else { 1.0 };
                let fnorm = (spring - 1.7e5 * vn.min(0.0)).max(0.0);
                let vt = cv - n * vn;
                let f = n * fnorm - vt / (vt.length() + 0.3) * 0.18 * fnorm;
                add_force(f, at, pos, &mut force, &mut torque);
            }
            self.tree_contact = now;
        }
        self.impacts.extend(new_impacts);

        // ------------------------------------------------------------ aero drag, winch
        force += -self.vel * self.vel.length() * sp().ch.air;
        if let Some(anchor) = self.winch {
            let hook = self.chassis_point(sp().hook);
            let d = anchor - hook;
            let len = d.length();
            if len > 0.5 {
                let stretch = len - self.winch_len;
                if stretch > 0.0 {
                    let dir = d / len;
                    let v = self.point_vel(hook).dot(dir);
                    let f = (stretch * 2.2e5 - v * 3.0e4).clamp(0.0, 1.0e5);
                    add_force(dir * f, hook, pos, &mut force, &mut torque);
                }
            }
        }

        if sp().ch.electric {
            self.electric_drive(dt, input, &long_force, &rr_torque);
        } else {
            self.geared_drive(dt, input, fwd, &long_force, &rr_torque);
        }

        // ------------------------------------------------------------ integrate rigid body
        self.vel += force / sp().mass * dt;
        let inv_rot = rot_m.transpose();
        let wb = inv_rot * self.ang;
        let tb = inv_rot * torque;
        let iw = sp().inertia * wb;
        let wb_new = wb + (tb - wb.cross(iw)) / sp().inertia * dt;
        self.ang = rot_m * wb_new;
        self.ang *= 1.0 - 0.04 * dt;
        self.pos += self.vel * dt;
        let dq = Quat::from_scaled_axis(self.ang * dt);
        self.rot = (dq * self.rot).normalize();
        if !self.pos.is_finite() || !self.vel.is_finite() || !self.ang.is_finite() || self.vel.length() > 90.0 {
            self.vel = Vec3::ZERO;
            self.ang = Vec3::ZERO;
            if !self.pos.is_finite() {
                self.pos = terrain.world.spawn;
                self.rot = Quat::IDENTITY;
            }
        }
    }

    /// Engine, clutch, gearbox and transfer case of the truck and the van, and their brakes.
    fn geared_drive(&mut self, dt: f32, input: &Controls, fwd: Vec3, long_force: &[f32; NW], rr_torque: &[f32; NW]) {
        // ------------------------------------------------------------ drivetrain
        let thr = self.throttle_out;
        let ratio = self.total_ratio();
        let driven: &[usize] = if self.awd { &[0, 1, 2, 3, 4, 5] } else { &[2, 3, 4, 5] };
        for i in 0..NW {
            self.wheels[i].omega += -long_force[i] * sp().wheel_r / sp().wheel_i * dt;
        }
        let e_rpm = rpm(self.engine_w);
        let mut thr_eff = thr;
        if self.shift_timer > 0.0 {
            self.shift_timer -= dt;
            thr_eff = 0.0;
        }
        if e_rpm < IDLE + 60.0 {
            thr_eff = thr_eff.max(saturate((IDLE + 60.0 - e_rpm) / 120.0) * 0.5);
        }
        if e_rpm > REDLINE {
            thr_eff = 0.0;
        }
        // a damaged engine loses power and misfires
        let health = self.engine_health;
        let misfire = if health < 0.5 && hash2i((self.engine_w * 3.0) as i32, (self.odometer * 50.0) as i32, 3) % 100 < ((0.5 - health) * 90.0) as u32 { 0.3 } else { 1.0 };
        let t_eng = engine_torque(e_rpm, thr_eff) * if thr_eff > 0.0 { lerp(0.35, 1.0, health) * misfire } else { 1.0 };
        self.engine_w += t_eng / ENGINE_I * dt;
        self.engine_load = lerp(self.engine_load, thr_eff, 0.01);
        // clutch
        let avg_w: f32 = driven.iter().map(|&i| self.wheels[i].omega).sum::<f32>() / driven.len() as f32;
        let w_in = avg_w * ratio;
        let moving = (avg_w * sp().wheel_r).abs() > 1.0;
        let want = if ratio == 0.0 || self.shift_timer > 0.0 {
            0.0
        } else if thr > 0.03 || moving {
            smoothstep(IDLE + 30.0, IDLE + 380.0, e_rpm).max(if moving { 1.0 } else { 0.0 })
        } else {
            0.0
        };
        self.clutch += (want - self.clutch).clamp(-dt * 6.0, dt * 3.0);
        if ratio != 0.0 && self.clutch > 0.001 {
            let n = driven.len() as f32;
            let j_lock = (self.engine_w - w_in) / (1.0 / ENGINE_I + ratio * ratio / (n * sp().wheel_i));
            let cap = 2300.0 * self.clutch * dt;
            let j = j_lock.clamp(-cap, cap);
            self.engine_w -= j / ENGINE_I;
            for &i in driven {
                self.wheels[i].omega += j * ratio / (n * sp().wheel_i);
            }
        }
        self.engine_w = self.engine_w.clamp(radps(330.0), radps(REDLINE + 200.0));
        // differential locks: each axle side to side
        if self.diff_lock {
            for a in 0..3 {
                let m = (self.wheels[a * 2].omega + self.wheels[a * 2 + 1].omega) * 0.5;
                self.wheels[a * 2].omega = m;
                self.wheels[a * 2 + 1].omega = m;
            }
        }
        // the two bogie axles are geared together through the middle axle
        {
            let m = (self.wheels[2].omega + self.wheels[3].omega) * 0.5;
            let r = (self.wheels[4].omega + self.wheels[5].omega) * 0.5;
            let d = (m - r) * 0.5;
            self.wheels[2].omega -= d;
            self.wheels[3].omega -= d;
            self.wheels[4].omega += d;
            self.wheels[5].omega += d;
        }
        // transfer case locked to the front axle
        if self.awd {
            let f = (self.wheels[0].omega + self.wheels[1].omega) * 0.5;
            let r = (self.wheels[2].omega + self.wheels[3].omega + self.wheels[4].omega + self.wheels[5].omega) * 0.25;
            let common = (2.0 * f + 4.0 * r) / 6.0;
            for i in 0..2 {
                self.wheels[i].omega += common - f;
            }
            for i in 2..6 {
                self.wheels[i].omega += common - r;
            }
        }
        // brakes, hand brake, rolling resistance (resistive torques never reverse the wheel)
        let brk = self.brake_out;
        for i in 0..NW {
            let front = i < 2;
            let mut t_res = rr_torque[i] + brk * if front { 17000.0 } else { 10000.0 };
            if input.handbrake && !front {
                t_res += 16000.0;
            }
            t_res += 40.0 + self.wheels[i].omega.abs() * 1.5;
            let dw = t_res / sp().wheel_i * dt;
            let w = &mut self.wheels[i];
            w.omega = if w.omega.abs() <= dw { 0.0 } else { w.omega - dw * w.omega.signum() };
            w.angle = (w.angle + w.omega * dt).rem_euclid(std::f32::consts::TAU * 64.0);
        }
        // automatic gear selection (on road speed, so wheel spin never causes hunting)
        if self.shift_timer <= 0.0 && self.gear >= 1 {
            let max_gear = if self.mode == DriveMode::Low { 3 } else { 5 };
            let min_gear = if self.mode == DriveMode::High { 2 } else { 1 };
            let g = self.gear;
            let v_fwd = self.vel.dot(fwd).abs();
            let range = self.range();
            let speed_rpm = |gear: i32| -> f32 { rpm(v_fwd / sp().wheel_r * GEARS[(gear - 1) as usize] * sp().final_drive * range) };
            if g < max_gear && speed_rpm(g) > lerp(1250.0, 2000.0, thr) && speed_rpm(g + 1) > 800.0 && self.clutch > 0.9 {
                self.gear += 1;
                self.shift_timer = 0.45;
            } else if g > min_gear && (speed_rpm(g) < 620.0 || (thr > 0.85 && speed_rpm(g) < 850.0 && speed_rpm(g - 1) < 1800.0)) {
                self.gear -= 1;
                self.shift_timer = 0.4;
            } else if g < min_gear {
                self.gear = min_gear;
            } else if g > max_gear {
                self.gear = max_gear;
            }
        }
    }

    /// One motor on the rear axle through a fixed gear and an open differential, fed by the battery and by a
    /// generator that has no connection to the wheels. Traction control, stability control and ABS as in any new car.
    fn electric_drive(&mut self, dt: f32, input: &Controls, long_force: &[f32; NW], rr_torque: &[f32; NW]) {
        let r = sp().wheel_r;
        let v = self.vel.dot(self.forward());
        let thr = self.throttle_out;
        // ---- what the driver asks of the motor
        let avg_w = (self.wheels[2].omega + self.wheels[3].omega + self.wheels[4].omega + self.wheels[5].omega) * 0.25;
        let wm = avg_w * EV_RATIO;
        self.motor_w = wm.abs();
        let dir = if self.reversing { -1.0 } else { 1.0 };
        let vmax = if self.reversing { 30.0 / 3.6 } else { EV_VMAX };
        let supply = if self.soc > 0.03 { EV_POWER } else { (self.gen_w * EV_EFF).max(8.0e3) };
        let peak = sp().t_max.min(supply / wm.abs().max(1.0)) * lerp(0.35, 1.0, self.engine_health);
        let mut want = thr * peak * saturate((vmax - v * dir) / 0.8) * dir;
        // off the pedal, and first of all when braking, the motor slows the car and charges the battery
        let take = sp().t_max.min(EV_REGEN / wm.abs().max(1.0)) * saturate((v.abs() - 0.8) / 2.0) * saturate((0.98 - self.soc) * 20.0);
        let recover = if thr < 0.02 { (0.22 + self.brake_out * 1.2).min(1.0) * take } else { 0.0 };
        want -= recover * wm.signum();
        // ---- traction control: the motor eases off as soon as a rear wheel runs ahead of the road (or behind it)
        self.esp_act = (self.esp_act - dt * 3.0).max(0.0);
        let slip = self.wheels[2..6].iter().filter(|w| w.grounded).fold(0.0f32, |m, w| m.max(w.slip * want.signum()));
        let allowed = if self.esp { 0.35 + 0.07 * v.abs() } else if recover > 0.0 { 0.5 + 0.1 * v.abs() } else { 1.0e9 };
        if slip > allowed {
            want *= (1.0 - (slip - allowed) / (0.4 + 0.06 * v.abs())).max(0.0);
            self.esp_act = 1.0;
        }
        self.motor_t += (want - self.motor_t).clamp(-4500.0 * dt, 2200.0 * dt * if want.abs() < self.motor_t.abs() { 2.0 } else { 1.0 });
        // ---- stability control: brakes one wheel when the car turns more, or less, than the steering asks for
        let mut esp_brake = [0.0f32; NW];
        if self.esp && v > 5.0 {
            let l = sp().axles[0] - sp().axles[1];
            let lim = 9.0 / v;
            let ask = (v * self.steer_angle.tan() / (l * (1.0 + (v / 32.0).powi(2)))).clamp(-lim, lim);
            let yaw = self.ang.dot(self.up());
            let err = yaw - ask;
            let over = err * yaw.signum();
            // (positive yaw turns left: the right-hand wheels are the outer ones)
            let left_turn = yaw > 0.0;
            if over > 0.10 {
                let k = saturate((over - 0.10) / 0.25);
                esp_brake[if left_turn { 1 } else { 0 }] = 2300.0 * k;
                self.motor_t *= 1.0 - 0.02 * k;
                self.esp_act = 1.0;
            } else if over < -0.16 && self.steer_angle.abs() > 0.02 {
                let k = saturate((-over - 0.16) / 0.3);
                let inner = if ask > 0.0 { 2 } else { 3 };
                esp_brake[inner] = 450.0 * k;
                esp_brake[inner + 2] = 450.0 * k;
                self.motor_t *= 1.0 - 0.01 * k;
                self.esp_act = 1.0;
            }
        }
        // ---- wheels: an open differential gives every side the same torque; the rotor turns with the rear wheels
        let rear_i = sp().wheel_i * 0.6 + 0.05 * EV_RATIO * EV_RATIO * 0.25;
        let t_wheel = self.motor_t * EV_RATIO * 0.25;
        let hold = thr < 0.03 && v.abs() < 0.35;
        for i in 0..NW {
            let front = i < 2;
            let inertia = if front { sp().wheel_i } else { rear_i };
            let w = &mut self.wheels[i];
            w.omega += (-long_force[i] * r + if front { 0.0 } else { t_wheel }) / inertia * dt;
            // friction brakes do what the motor does not; ABS lets go of a wheel that is about to lock
            let mut b = self.brake_out * if front { 2700.0 } else { 600.0 } + if hold { 300.0 } else { 0.0 };
            b += esp_brake[i];
            if v.abs() > 1.5 && w.grounded && -w.slip * v.signum() > 0.25 + 0.09 * v.abs() {
                b *= 0.12;
            }
            if input.handbrake && !front {
                b += 1300.0;
            }
            let t_res = rr_torque[i] * 0.75 + b + 2.0 + w.omega.abs() * 0.03;
            let dw = t_res / inertia * dt;
            w.omega = if w.omega.abs() <= dw { 0.0 } else { w.omega - dw * w.omega.signum() };
        }
        // the third pair of wheels is the second one again: they turn as one
        for i in 2..4 {
            let m = (self.wheels[i].omega + self.wheels[i + 2].omega) * 0.5;
            self.wheels[i].omega = m;
            self.wheels[i + 2].omega = m;
        }
        for w in &mut self.wheels {
            w.angle = (w.angle + w.omega * dt).rem_euclid(std::f32::consts::TAU * 64.0);
        }
        // ---- energy: battery and generator
        let mech = self.motor_t * wm;
        let elec = if mech > 0.0 { mech / EV_EFF } else { mech * EV_EFF } + 600.0;
        self.power = lerp(self.power, elec, dt * 8.0);
        self.gen_hold = (self.gen_hold - dt).max(0.0);
        let low = self.soc < 0.2;
        if self.soc < 0.96 && (low || (!self.ev_first && self.power > 45.0e3)) {
            self.gen_hold = 4.0;
        }
        let gen_want = if self.gen_hold <= 0.0 { 0.0 } else { (if low { 40.0e3f32 } else { 18.0e3 }).max(self.power * 0.7).min(GEN_POWER) };
        self.gen_w += (gen_want - self.gen_w).clamp(-60.0e3 * dt, 45.0e3 * dt);
        let rpm_want = if self.gen_hold <= 0.0 { 0.0 } else { lerp(1300.0, 5600.0, self.gen_w / GEN_POWER) };
        self.gen_rpm += (rpm_want - self.gen_rpm).clamp(-2500.0 * dt, 3000.0 * dt);
        self.soc = (self.soc + (self.gen_w - elec) / EV_BATTERY * dt).clamp(0.0, 1.0);
        self.engine_load = lerp(self.engine_load, self.gen_w / GEN_POWER, 0.01);
    }

    /// Ground contact of one chassis point. Returns the contact normal and normal velocity when touching.
    #[allow(clippy::too_many_arguments)]
    fn contact_point(&self, p: Vec3, k: f32, force: &mut Vec3, torque: &mut Vec3, belly: &mut f32, terrain: &mut Terrain, low: bool) -> Option<(Vec3, f32)> {
        let mut out = None;
        let (g, rigid) = terrain.solid(p.x, p.z);
        let pen = g - p.y;
        if pen > 0.0 {
            let n = terrain.normal(p.x, p.z, 0.2);
            let v = self.point_vel(p);
            let vn = v.dot(n);
            let s = terrain.surface(p.x, p.z);
            let soft = if rigid { 0.0 } else { s.softness() };
            // soft ground yields under the belly instead of acting like concrete
            let kk = k * lerp(1.0, 0.35, soft);
            let fnorm = (kk * pen.min(0.5) - 5.0e4 * vn).max(0.0);
            let vt = v - n * vn;
            let vtl = vt.length();
            // slick mud lubricates the belly but drags on it viscously
            let mu = lerp(0.55, 0.4, soft);
            let fr = -vt / (vtl + 0.25) * mu * fnorm - vt * (7000.0 * soft * saturate(pen * 6.0));
            let f = n * fnorm + fr;
            *force += f;
            *torque += (p - self.pos).cross(f);
            if low {
                *belly += saturate(pen * 8.0);
                if soft > 0.2 && pen > 0.03 {
                    terrain.dent(p.x, p.z, 0.25, p.y + 0.02);
                }
            }
            out = Some((n, vn));
        }
        if let Some(wl) = terrain.water(p.x, p.z) {
            let d = (wl - p.y).clamp(0.0, 0.8);
            if d > 0.0 {
                let flow = terrain.world.flow_at(p.x, p.z);
                let rel = self.point_vel(p) - Vec3::new(flow.x, 0.0, flow.y);
                let f = -rel * rel.length() * 150.0 * d + Vec3::Y * 1500.0 * d;
                *force += f;
                *torque += (p - self.pos).cross(f);
            }
        }
        out
    }

    /// Instances of all vehicle parts for rendering.
    pub fn render_parts(&self, m: &VehicleModels, out: &mut Vec<Dyn>) {
        let cm = self.chassis_matrix();
        let center = self.chassis_point(Vec3::new(-0.3, 1.0, 0.0));
        let tint = [1.0, 1.0, 1.0, self.dirt];
        let wheel_dirt = [1.0, 1.0, 1.0, saturate(self.dirt * 1.6 + 0.1)];
        let clean = [1.0, 1.0, 1.0, 0.0];
        let wet = self.mud_wet;
        // extra.z = how wet the mud is, extra.w = which dirt pattern (1 bodywork, 2 wheel, 0 plain)
        let mut push_k = |model: usize, mat: Mat4, tint: [f32; 4], kind: f32| {
            let mut inst = Instance::new(mat, tint);
            inst.extra[2] = wet;
            inst.extra[3] = kind;
            out.push(Dyn { model, inst, center, radius: 5.5 });
        };
        if current() == 2 {
            if let Some(e) = &m.ez60 {
                push_k(e.body, cm, tint, 1.0);
                // (-1: the inside of a closed car, where neither rain nor mud gets)
                push_k(e.interior, cm, [1.0, 1.0, 1.0, 0.0], -1.0);
                let k = sp().wheel_r / SPECS[0].wheel_r;
                for (i, w) in self.wheels.iter().enumerate().take(4) {
                    let hub = cm * Mat4::from_translation(Vec3::new(w.ax, -sp().ch.droop + w.comp, w.az)) * Mat4::from_rotation_y(w.steer);
                    push_k(e.wheel[i % 2], hub * Mat4::from_rotation_z(-w.angle) * Mat4::from_scale(Vec3::splat(k)), [1.0, 1.0, 1.0, saturate(self.dirt * 0.9 - 0.02 + w.clog * 0.85)], 2.0);
                    push_k(e.caliper[i], hub, clean, 0.0);
                }
                let turn = Mat4::from_quat(Quat::from_axis_angle(e.steer_axis, self.steer_angle * 13.0));
                push_k(e.steer, cm * Mat4::from_translation(e.steer_hub) * turn, clean, -1.0);
            }
            return;
        }
        if current() == 1 {
            // the van: its body, four wheels (the truck's, at the van's size), the steering wheel
            push_k(m.van_body, cm, tint, 1.0);
            let (kr, kw) = (sp().wheel_r / SPECS[0].wheel_r, sp().wheel_w / SPECS[0].wheel_w);
            for (i, w) in self.wheels.iter().enumerate().take(4) {
                let mut local = Mat4::from_translation(Vec3::new(w.ax, -DROOP + w.comp, w.az)) * Mat4::from_rotation_y(w.steer);
                local *= if w.az < 0.0 { Mat4::from_rotation_y(std::f32::consts::PI) * Mat4::from_rotation_z(w.angle) } else { Mat4::from_rotation_z(-w.angle) };
                push_k(m.wheel, cm * local * Mat4::from_scale(Vec3::new(kr, kr, kw)), [1.0, 1.0, 1.0, saturate(self.dirt * 0.9 + 0.08 + self.wheels[i].clog * 0.85)], 2.0);
            }
            let sw = Mat4::from_translation(crate::van_mesh::STEER_HUB) * Mat4::from_rotation_z(0.95) * Mat4::from_rotation_y(-self.steer_angle * 7.0) * Mat4::from_scale(Vec3::splat(0.82));
            push_k(m.steering, cm * sw, [1.0, 1.0, 1.0, 0.0], 0.0);
            return;
        }
        push_k(m.body, cm, tint, 1.0);
        let wheel_tints: Vec<[f32; 4]> = self.wheels.iter().map(|w| [1.0, 1.0, 1.0, saturate(self.dirt * 0.9 + 0.08 + w.clog * 0.85)]).collect();
        let mut hub_y = [0.0f32; NW];
        for (i, w) in self.wheels.iter().enumerate() {
            let y = -DROOP + w.comp;
            hub_y[i] = y;
            let left = w.az < 0.0;
            let mut local = Mat4::from_translation(Vec3::new(w.ax, y, w.az)) * Mat4::from_rotation_y(w.steer) * Mat4::from_rotation_x(w.bent * 1.5);
            if left {
                local *= Mat4::from_rotation_y(std::f32::consts::PI) * Mat4::from_rotation_z(w.angle);
            } else {
                local *= Mat4::from_rotation_z(-w.angle);
            }
            push_k(m.wheel, cm * local, wheel_tints[i], 2.0);
        }
        let mut axle_y = [0.0f32; 3];
        for a in 0..3 {
            let (yl, yr) = (hub_y[a * 2], hub_y[a * 2 + 1]);
            let ax = sp().axles[a];
            let roll = -((yr - yl) / (2.0 * sp().track)).atan();
            let ym = (yl + yr) * 0.5;
            axle_y[a] = ym;
            let local = Mat4::from_translation(Vec3::new(ax, ym, 0.0)) * Mat4::from_rotation_x(roll);
            push_k(if a == 0 { m.axle_f } else { m.axle_r }, cm * local, wheel_dirt, 0.0);
            if a == 0 {
                for (s, y) in [(-1.0f32, yl), (1.0, yr)] {
                    let lower = Vec3::new(ax + 0.14, y + 0.03 + (ym - y) * 0.4, s * 0.6);
                    let upper = Vec3::new(ax + 0.24, 0.52, s * 0.5);
                    let d = upper - lower;
                    let len = d.length();
                    let q = Quat::from_rotation_arc(Vec3::Y, d / len);
                    push_k(m.shock, cm * Mat4::from_translation(lower) * Mat4::from_quat(q) * Mat4::from_scale(Vec3::new(1.0, len, 1.0)), wheel_dirt, 0.0);
                }
            }
        }
        // prop shafts: transfer case -> front axle, -> middle axle, middle -> rear axle
        let spin = (self.wheels[2].angle + self.wheels[3].angle) * 0.5 * sp().final_drive;
        let mut shaft = |p0: Vec3, p1: Vec3| {
            let d = p1 - p0;
            let len = d.length();
            let q = Quat::from_rotation_arc(Vec3::X, d / len);
            push_k(m.shaft, cm * Mat4::from_translation(p0) * Mat4::from_quat(q) * Mat4::from_rotation_x(spin) * Mat4::from_scale(Vec3::new(len, 1.0, 1.0)), wheel_dirt, 0.0);
        };
        shaft(Vec3::new(0.5, 0.22, 0.12), Vec3::new(sp().axles[0] - 0.43, axle_y[0] + 0.03, 0.12));
        shaft(Vec3::new(-0.1, 0.22, 0.12), Vec3::new(sp().axles[1] + 0.43, axle_y[1] + 0.03, 0.12));
        shaft(Vec3::new(sp().axles[1] - 0.3, axle_y[1] + 0.12, 0.12), Vec3::new(sp().axles[2] + 0.43, axle_y[2] + 0.03, 0.12));
        // bogie balance springs rock with the two rear axles
        let bogie_c = (sp().axles[1] + sp().axles[2]) * 0.5;
        for s in 0..2 {
            let (ym, yr) = (hub_y[2 + s], hub_y[4 + s]);
            let ang = ((ym - yr) / (sp().axles[1] - sp().axles[2])).atan();
            let z = if s == 0 { -0.47 } else { 0.47 };
            let local = Mat4::from_translation(Vec3::new(bogie_c, (ym + yr) * 0.5 + 0.2, z)) * Mat4::from_rotation_z(ang);
            push_k(m.spring, cm * local, wheel_dirt, 0.0);
        }
        // steering wheel and gauges
        let sw = Mat4::from_translation(STEER_HUB) * Mat4::from_rotation_z(0.62) * Mat4::from_rotation_y(-self.steer_angle * 7.0);
        push_k(m.steering, cm * sw, clean, 0.0);
        let a_speed = lerp(-2.2, 2.2, saturate(self.speed_fwd.abs() * 3.6 / 100.0));
        let a_rpm = lerp(-2.2, 2.2, saturate(self.rpm() / 3000.0));
        push_k(m.needle, cm * Mat4::from_translation(GAUGE_SPEED - Vec3::X * 0.006) * Mat4::from_rotation_x(a_speed), clean, 0.0);
        push_k(m.needle, cm * Mat4::from_translation(GAUGE_RPM - Vec3::X * 0.006) * Mat4::from_rotation_x(a_rpm), clean, 0.0);
    }

    /// Headlight positions, direction and per-lamp state.
    pub fn lamps(&self) -> ([Vec3; 2], Vec3) {
        let dir = (self.forward() * 0.994 - self.up() * 0.1).normalize();
        ([self.chassis_point(sp().lamps[0]), self.chassis_point(sp().lamps[1])], dir)
    }
}

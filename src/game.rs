//! Game state: simulation update, input handling, HUD and frame submission.
use crate::camera::{CamMode, CameraCtl};
use crate::env::Env;
use crate::hud::*;
use crate::particles::{ParticleInst, Particles};
use crate::render::*;
use crate::render_fx::FxInput;
use crate::scene::{Dyn, Scene};
use crate::terrain::Terrain;
use crate::util::*;
use crate::vehicle::{Controls, DriveMode, Vehicle};
use glam::{Mat4, Quat, Vec2, Vec3};

#[derive(Default, Clone, Copy)]
pub struct InputState {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    pub handbrake: bool,
    pub mouse_dx: f32,
    pub mouse_dy: f32,
    pub scroll: f32,
    // edge-triggered actions for this frame
    pub toggle_diff: bool,
    pub toggle_awd: bool,
    pub gear_up: bool,
    pub gear_down: bool,
    pub next_cam: bool,
    pub reset: bool,
    pub respawn: bool,
    pub pause: bool,
    pub lights: bool,
    pub time_fwd: bool,
    pub time_back: bool,
    pub help: bool,
    pub winch: bool,
    pub menu_up: bool,
    pub menu_down: bool,
    pub menu_select: bool,
    pub hud_toggle: bool,
    pub repair: bool,
    pub strap: bool,
    pub weather: bool,
    pub hitch: bool,
    pub swap_vehicle: bool,
}

pub struct Game {
    pub terrain: Terrain,
    pub veh: Vehicle,
    pub env: Env,
    pub hour: f32,
    pub cam: CameraCtl,
    pub scene: Scene,
    lists: DrawLists,
    dyns: Vec<Dyn>,
    particles: Particles,
    pinst: Vec<ParticleInst>,
    hud: Hud,
    pub time: f32,
    pub frame: u32,
    pub paused: bool,
    pub menu_sel: usize,
    pub show_help: bool,
    pub show_hud: bool,
    steer: f32,
    throttle: f32,
    pub quit: bool,
    pub camera: Camera,
    pub fps: f32,
    toast: (String, f32),
    /// GPU stage timings on screen (F3)
    pub show_prof: bool,
    prof_ms: [f32; 6],
    rt_list: Vec<crate::rt::RtInst>,
    intro: f32,
    pub audio: crate::audio::AudioParams,
    pub grass_on: bool,
    pub render_scale: f32,
    shake: f32,
    knock_cool: f32,
    npcs: crate::npc::Npcs,
    wildlife: crate::wildlife::Wildlife,
    pub debris: crate::debris::Debris,
    pub trailer: crate::trailer::Trailer,
    pub mission: Mission,
    marker: usize,
    rubble_cd: f32,
    /// lumps of mud in flight
    clod_models: [usize; 3],
    /// lights far beyond the edge of the map: a settlement, a mast (position, colour, size, power)
    far_lights: Vec<(Vec3, [f32; 3], f32, f32)>,
    glow_tmp: Vec<(Vec3, [f32; 3], f32, f32)>,
    /// which street lamps still stand (the baked light is made again round one that falls)
    lamp_alive: Vec<bool>,
    trailer_models: crate::trailer::TrailerModels,
    pub ripple: crate::ripple::Ripple,
    wet_prev: [f32; 8],
    /// weather: is it raining, how hard right now, how wet the ground is, how grey the sky
    pub raining: bool,
    pub rain: f32,
    pub wetness: f32,
    pub overcast: f32,
    weather_t: f32,
    wrng: Rng,
    chimneys: Vec<Vec3>,
    casc_prev: [(Mat4, f32, Vec3, f32); 4],
    casc_sun: Vec3,
}

/// Places the haulage jobs run between: (name, x, z).
const PLACES: [(&str, f32, f32); 4] = [("THE CHAPEL", -165.0, 122.5), ("THE SAWMILL YARD", -48.0, 147.0), ("THE LAST HOUSE ON SOUTH STREET", -103.5, 61.0), ("THE FORESTERS AT THE FORD", 136.5, 47.0)];
const SAWMILL: usize = 1;

#[derive(Clone, Copy, PartialEq)]
pub enum Stage {
    /// take what is in the bed to this place
    Deliver(usize),
    /// drive to the sawmill for a load of logs
    Fetch,
}

pub struct Mission {
    pub stage: Stage,
    timer: f32,
    pub runs: u32,
    pub delivered: u32,
    pub loaded: u32,
}

impl Mission {
    fn place(&self) -> usize {
        match self.stage {
            Stage::Deliver(p) => p,
            Stage::Fetch => SAWMILL,
        }
    }
    pub fn target(&self) -> Vec2 {
        let p = PLACES[self.place()];
        Vec2::new(p.1, p.2)
    }
    pub fn text(&self) -> String {
        match self.stage {
            Stage::Deliver(p) => format!("DELIVER THE LOAD TO {}", PLACES[p].0),
            Stage::Fetch => "FETCH A LOAD OF LOGS FROM THE SAWMILL YARD".to_string(),
        }
    }
}

const MENU: [&str; 7] = ["RESUME", "RECOVER VEHICLE", "RETURN TO VILLAGE", "TIME OF DAY", "TOGGLE GRASS", "RENDER SCALE", "QUIT"];

/// How far the light of a street lamp carries, metres.
const LAMP_REACH: f32 = 32.0;

impl Game {
    pub fn new(r: &mut Renderer, terrain: Terrain, hour: f32) -> Game {
        let mut scene = Scene::new(r, &terrain.world);
        let veh = Vehicle::new(terrain.world.spawn, terrain.world.spawn_yaw);
        let npcs = crate::npc::Npcs::new(&terrain.world);
        let wildlife = crate::wildlife::Wildlife::new(&terrain.world);
        let debris = crate::debris::Debris::new(&scene.debris_models, &terrain.world);
        let trailer_models = crate::trailer::TrailerModels::build(r);
        // a pillar of light over the place the current task points to
        let marker = {
            use crate::mesh::*;
            let mut b = MeshBuilder::new();
            b.mat(crate::texgen::L_WHITE, M_EMISSIVE, rgb(1.0, 0.62, 0.12), 0.5);
            let ring: Vec<Vec3> = (0..=28).map(|i| {
                let a = i as f32 / 28.0 * std::f32::consts::TAU;
                Vec3::new(a.cos() * 6.0, 0.25, a.sin() * 6.0)
            }).collect();
            b.tube(&ring, &|_| 0.06, 5, false);
            r.add_model(&ModelDesc { opaque: b.finish(), cutout: Mesh::default() })
        };
        let clod_models = {
            use crate::mesh::*;
            [3.1f32, 7.7, 12.9].map(|sd| {
                let mut b = MeshBuilder::new();
                b.mat(crate::texgen::L_MUD, M_DEFAULT, rgb(1.0, 1.0, 1.0), 0.72);
                b.uv_scale = 0.3;
                b.uv_off = Vec2::new(sd * 0.13, sd * 0.29);
                b.blob(Vec3::ZERO, Vec3::new(1.0, 0.5, 0.8), 4, |d| {
                    0.24 * (d.x * 3.1 + sd).sin() * (d.y * 2.7 - sd).cos() + 0.16 * (d.z * 5.3 + d.x * 4.1 + sd * 2.0).sin() + 0.08 * (d.y * 9.0 + d.z * 7.0 - sd).sin()
                });
                r.add_model(&ModelDesc { opaque: b.finish(), cutout: Mesh::default() })
            })
        };
        scene.grow(r.model_count());
        // the beacon is a beam of light: rays pass through it
        scene.rt_skip.push(marker);
        scene.rt_skip.extend_from_slice(&clod_models);
        let far_lights = {
            let mut v = Vec::new();
            let mut rng = Rng::new(4711);
            let fh = crate::world::far_height;
            // a settlement on the far slope to the east, a smaller one north-west
            for (c, n, spread) in [(Vec2::new(520.0, 150.0), 34, 120.0), (Vec2::new(-470.0, 380.0), 12, 60.0), (Vec2::new(120.0, 560.0), 16, 80.0)] {
                for _ in 0..n {
                    let p = c + Vec2::new(rng.sf() * spread, rng.sf() * spread * 0.6);
                    let col = if rng.chance(0.7) { [1.0, 0.66, 0.34] } else if rng.chance(0.5) { [0.8, 0.95, 0.85] } else { [1.0, 0.85, 0.6] };
                    v.push((Vec3::new(p.x, fh(p.x, p.y) + rng.range(3.0, 8.0), p.y), col, 0.5, rng.range(3.0, 8.0)));
                }
            }
            // a radio mast on a hill: three red lamps up its height
            let m = Vec2::new(330.0, -420.0);
            let base = fh(m.x, m.y);
            for k in 0..3 {
                v.push((Vec3::new(m.x, base + 22.0 + k as f32 * 24.0, m.y), [1.0, 0.07, 0.03], 0.6, 5.0));
            }
            v
        };
        // the street lamps: sorted into the grid the shaders find them through, and their light on the ground baked
        let lamp_alive = {
            let w = &terrain.world;
            // some burn the orange of sodium, some an older, greener white
            let lamps: Vec<(Vec3, [f32; 3])> = w
                .lamps
                .iter()
                .map(|l| {
                    let warm = ((l.0.x * 0.37 + l.0.z * 0.91).sin() * 43758.5).fract().abs() > 0.35;
                    (l.0, if warm { [1.0, 0.6, 0.27] } else { [1.0, 0.7, 0.42] })
                })
                .collect();
            r.lamps = crate::render::LampSet::build(&lamps, LAMP_REACH, crate::world::WORLD);
            let alive = vec![true; lamps.len()];
            let t0 = std::time::Instant::now();
            let hm = crate::world::HM;
            let map = crate::lampmap::bake(&r.lamps, &alive, &w.height, &w.boxes, [0, 0, hm, hm]);
            r.upload_lamp_light(0, 0, hm as u32, hm as u32, &map);
            if std::env::var("DIRT_STATS").is_ok() {
                println!("street lamps: {} (room for {}), light baked in {:.0} ms", lamps.len(), crate::render::PL_MAX, t0.elapsed().as_secs_f32() * 1000.0);
            }
            alive
        };
        // the trailer waits just behind the truck, uncoupled
        let mut trailer = crate::trailer::Trailer::new(Vec3::ZERO, 0.0);
        trailer.park_behind(&veh, &terrain, 0.9);
        // stoves are lit in a few of the houses and in the bath-house
        let mut chimneys = Vec::new();
        for (k, p) in terrain.world.props.iter().filter(|p| matches!(p.kind, crate::world::PropKind::House | crate::world::PropKind::Banya)).enumerate() {
            let local = if p.kind == crate::world::PropKind::House { Vec3::new(1.3, 6.55, 0.7) } else { Vec3::new(-1.0, 4.7, -0.6) };
            if k % 2 == 0 || p.kind == crate::world::PropKind::Banya {
                chimneys.push(p.pos + Quat::from_rotation_y(p.yaw) * local);
            }
        }
        let mut cam = CameraCtl::new();
        // open on a three-quarter front view of the truck; the camera swings behind once you drive off
        cam.yaw = terrain.world.spawn_yaw - 0.5;
        cam.pitch = -0.16;
        cam.dist = 11.0;
        cam.intro_view = true;
        let camera = Camera { pos: terrain.world.spawn + Vec3::new(-8.0, 3.0, 4.0), dir: Vec3::X, up: Vec3::Y, fov_y: 1.0, near: 0.2, aspect: 1.6 };
        Game {
            terrain,
            veh,
            env: Env::from_hour(hour),
            hour,
            cam,
            scene,
            lists: DrawLists::default(),
            dyns: Vec::new(),
            particles: Particles::new(),
            pinst: Vec::new(),
            hud: Hud::default(),
            time: 0.0,
            frame: 0,
            paused: false,
            menu_sel: 0,
            show_help: true,
            show_hud: true,
            steer: 0.0,
            throttle: 0.0,
            quit: false,
            camera,
            fps: 60.0,
            toast: (String::new(), 0.0),
            show_prof: false,
            prof_ms: [0.0; 6],
            rt_list: Vec::new(),
            intro: 0.0,
            audio: Default::default(),
            grass_on: true,
            render_scale: r.quality.render_scale,
            shake: 0.0,
            knock_cool: 0.0,
            npcs,
            wildlife,
            debris,
            trailer,
            mission: Mission { stage: Stage::Deliver(0), timer: 0.0, runs: 0, delivered: 0, loaded: 0 },
            marker,
            rubble_cd: 0.0,
            clod_models,
            far_lights,
            glow_tmp: Vec::new(),
            lamp_alive,
            trailer_models,
            ripple: crate::ripple::Ripple::new(),
            wet_prev: [0.0; 8],
            raining: false,
            rain: 0.0,
            wetness: 0.0,
            overcast: 0.0,
            weather_t: 150.0,
            wrng: Rng::new(4242),
            chimneys,
            casc_prev: [(Mat4::IDENTITY, 1.0, Vec3::ZERO, 1.0); 4],
            casc_sun: Vec3::ZERO,
        }
    }

    /// Overcast turns sun and blue sky into a bright, even, grey-white light with mist.
    fn weather_env(&mut self) {
        let oc = self.overcast;
        if oc <= 0.0 {
            return;
        }
        let rain = self.rain;
        let e = &mut self.env;
        let lum = (e.amb_sky + e.amb_horizon).dot(Vec3::splat(1.0 / 6.0)) + e.sun_color.dot(Vec3::splat(1.0 / 3.0)) * 0.09 * e.sun_dir.y.max(0.05);
        let grey = Vec3::new(0.88, 0.95, 1.05) * lum * 1.0;
        e.sun_color *= 1.0 - 0.93 * oc;
        e.sun_disc *= 1.0 - oc;
        // an overcast sky is the brightest thing in the picture: near-white, several times the ground
        e.amb_sky = e.amb_sky.lerp(grey * 1.25, oc);
        e.amb_horizon = e.amb_horizon.lerp(grey * 1.5, oc);
        e.amb_ground = e.amb_ground.lerp(e.amb_ground * 1.5, oc);
        e.fog_color = e.fog_color.lerp(grey * lerp(1.0, 0.6, e.night), oc);
        e.exposure *= 1.0 - 0.1 * oc;
        e.fog_density *= 1.0 + 0.9 * oc + 0.5 * rain;
        e.sun_scatter *= 1.0 - 0.8 * oc;
        e.cloudiness = e.cloudiness.max(oc);
        e.wind_strength *= 1.0 + 0.8 * rain;
    }

    /// Haulage jobs: stop inside the marked ring to load or unload.
    fn mission_update(&mut self, dt: f32) {
        let t = self.mission.target();
        let d = (Vec2::new(self.veh.pos.x, self.veh.pos.z) - t).length();
        if d < 6.5 && self.veh.vel.length() < 0.7 {
            self.mission.timer += dt;
        } else {
            self.mission.timer = 0.0;
        }
        if self.mission.timer < 1.2 {
            return;
        }
        self.mission.timer = 0.0;
        match self.mission.stage {
            Stage::Fetch => {
                self.debris.load_logs(&self.scene.debris_models, &self.veh, 6);
                // jobs alternate between the three customers
                let next = [2, 3, 0][(self.mission.runs as usize) % 3];
                self.mission.stage = Stage::Deliver(next);
                self.say("SIX LOGS LOADED - STRAP THEM DOWN (U)");
                self.audio.hit(crate::audio::HIT_KNOCK, 0.6);
            }
            Stage::Deliver(_) => {
                let (n, total) = self.debris.deliver(&self.veh);
                self.mission.runs += 1;
                self.mission.delivered += n as u32;
                self.mission.loaded += total as u32;
                self.mission.stage = Stage::Fetch;
                let msg = if total == 0 || n == total { format!("DELIVERED - ALL {n} PIECES ARRIVED") } else if n == 0 { "NOTHING LEFT IN THE BED - THE LOAD WAS LOST".to_string() } else { format!("DELIVERED {n} OF {total} - THE REST IS ON THE ROAD") };
                self.say(&msg);
                self.audio.hit(crate::audio::HIT_THUD, 0.5);
            }
        }
    }

    pub fn say(&mut self, s: &str) {
        self.toast = (s.to_string(), 2.6);
    }

    pub fn update(&mut self, dt: f32, inp: &InputState, aspect: f32) {
        let dt = dt.min(0.05);
        if dt > 0.0 {
            self.fps = lerp(self.fps, 1.0 / dt, 0.05);
        }
        if inp.pause {
            self.paused = !self.paused;
            self.menu_sel = 0;
        }
        if inp.hud_toggle {
            self.show_hud = !self.show_hud;
        }
        if self.paused {
            if inp.menu_up {
                self.menu_sel = (self.menu_sel + MENU.len() - 1) % MENU.len();
            }
            if inp.menu_down {
                self.menu_sel = (self.menu_sel + 1) % MENU.len();
            }
            if inp.time_fwd || (self.menu_sel == 3 && inp.menu_select) {
                self.hour = (self.hour + 1.0).rem_euclid(24.0);
            }
            if inp.time_back {
                self.hour = (self.hour - 1.0).rem_euclid(24.0);
            }
            if inp.menu_select {
                match self.menu_sel {
                    0 => self.paused = false,
                    1 => {
                        self.veh.reset_upright(&self.terrain);
                        self.paused = false;
                    }
                    2 => {
                        self.veh.teleport(self.terrain.world.spawn, self.terrain.world.spawn_yaw);
                        self.paused = false;
                    }
                    4 => self.grass_on = !self.grass_on,
                    5 => {
                        // cycle the internal resolution: lower = faster, the image is upscaled
                        let steps = [0.5, 0.6, 0.75, 0.85, 1.0];
                        let i = steps.iter().position(|v| *v > self.render_scale + 0.01).unwrap_or(0);
                        self.render_scale = steps[i];
                    }
                    6 => self.quit = true,
                    _ => {}
                }
            }
            self.env = Env::from_hour(self.hour);
            self.weather_env();
            // camera still orbits while paused
            self.camera = self.cam.update(dt, &self.veh, &self.terrain, (inp.mouse_dx, inp.mouse_dy), inp.scroll, aspect);
            self.audio.paused = true;
            return;
        }
        self.audio.paused = false;
        self.time += dt;
        self.intro += dt;
        // ---- toggles
        let electric = crate::vehicle::sp().ch.electric;
        if electric && inp.toggle_awd {
            self.say("NO FRONT MOTOR: REAR-WHEEL DRIVE ONLY");
        } else if inp.toggle_awd {
            self.veh.awd = !self.veh.awd;
            self.say(if self.veh.awd { "ALL-WHEEL DRIVE ENGAGED" } else { "REAR-WHEEL DRIVE" });
        }
        if electric && inp.toggle_diff {
            self.veh.esp = !self.veh.esp;
            self.say(if self.veh.esp { "ESP ON" } else { "ESP OFF" });
        } else if inp.toggle_diff {
            self.veh.diff_lock = !self.veh.diff_lock;
            self.say(if self.veh.diff_lock { "DIFFERENTIALS LOCKED" } else { "DIFFERENTIALS OPEN" });
        }
        if electric && (inp.gear_up || inp.gear_down) {
            self.veh.ev_first = inp.gear_down;
            self.say(if self.veh.ev_first { "BATTERY FIRST: GENERATOR OFF" } else { "HYBRID: GENERATOR STARTS WHEN NEEDED" });
        } else if inp.gear_up || inp.gear_down {
            let m = self.veh.mode;
            self.veh.mode = match (m, inp.gear_up) {
                (DriveMode::Low, true) => DriveMode::Auto,
                (DriveMode::Auto, true) => DriveMode::High,
                (DriveMode::High, false) => DriveMode::Auto,
                (DriveMode::Auto, false) => DriveMode::Low,
                (m, _) => m,
            };
            let s = match self.veh.mode {
                DriveMode::Low => "LOW RANGE",
                DriveMode::Auto => "AUTO",
                DriveMode::High => "HIGH (2ND GEAR START)",
            };
            self.say(s);
        }
        if inp.next_cam {
            self.cam.next_mode();
        }
        if inp.reset {
            self.veh.reset_upright(&self.terrain);
            self.say("VEHICLE RECOVERED");
            if self.trailer.hitched {
                self.trailer.park_behind(&self.veh, &self.terrain, 0.0);
            }
        }
        if inp.respawn {
            self.veh.teleport(self.terrain.world.spawn, self.terrain.world.spawn_yaw);
            self.veh.winch = None;
            self.veh.repair();
            self.scene.damage.repair();
            if self.trailer.hitched {
                self.trailer.park_behind(&self.veh, &self.terrain, 0.0);
            }
        }
        if inp.repair {
            self.veh.repair();
            self.scene.damage.repair();
            self.say("VEHICLE REPAIRED");
        }
        if inp.lights {
            self.veh.headlights = !self.veh.headlights;
        }
        if inp.help {
            self.show_help = !self.show_help;
        }
        if inp.time_fwd {
            self.hour = (self.hour + 0.5).rem_euclid(24.0);
        }
        if inp.time_back {
            self.hour = (self.hour - 0.5).rem_euclid(24.0);
        }
        if inp.winch {
            if self.veh.winch.is_some() {
                self.veh.winch = None;
                self.say("WINCH RELEASED");
            } else {
                // nearest sturdy tree roughly ahead of the truck
                let hook = self.veh.hook();
                let f = self.veh.forward();
                let mut best: Option<(f32, Vec3)> = None;
                for c in &self.terrain.world.cyls {
                    if c.r < 0.1 || c.r > 0.45 {
                        continue;
                    }
                    let p = Vec3::new(c.x, self.terrain.world.base_h(c.x, c.z) + 0.9, c.z);
                    let d = p - hook;
                    let dist = d.length();
                    if !(4.0..28.0).contains(&dist) || d.normalize().dot(f) < 0.35 {
                        continue;
                    }
                    let score = dist * (1.6 - d.normalize().dot(f));
                    if best.is_none_or(|b| score < b.0) {
                        best = Some((score, p));
                    }
                }
                if let Some((_, p)) = best {
                    self.veh.winch = Some(p);
                    self.veh.winch_len = (p - hook).length();
                    self.say("WINCH ATTACHED");
                } else {
                    self.say("NO TREE IN REACH");
                }
            }
        }
        if self.veh.winch.is_some() {
            // reel in steadily; release automatically when close
            self.veh.winch_len -= 0.55 * dt;
            if self.veh.winch_len < 3.2 {
                self.veh.winch = None;
                self.say("WINCH RELEASED");
            }
        }
        self.env = Env::from_hour(self.hour);
        // ---- weather: showers come and go on their own, or on demand
        if inp.weather {
            self.raining = !self.raining;
            self.weather_t = if self.raining { 110.0 } else { 240.0 };
            self.say(if self.raining { "RAIN IS COMING" } else { "THE SKY IS CLEARING" });
        }
        self.weather_t -= dt;
        if self.weather_t <= 0.0 {
            self.raining = !self.raining;
            self.weather_t = if self.raining { 100.0 } else { 260.0 };
        }
        let target = if self.raining { 1.0 } else { 0.0 };
        // clouds gather first, then the rain starts; the ground stays wet long after it stops
        self.overcast += (target - self.overcast).clamp(-dt / 25.0, dt / 9.0);
        let rain_target = if self.raining { smoothstep(0.55, 1.0, self.overcast) } else { 0.0 };
        self.rain += (rain_target - self.rain).clamp(-dt / 8.0, dt / 6.0);
        self.wetness = (self.wetness + self.rain * dt / 22.0 - (1.0 - self.rain) * (1.0 - self.overcast * 0.6) * dt / 170.0).clamp(0.0, 1.0);
        self.terrain.world.rain_wet = self.wetness;
        self.terrain.world.water_rise = self.wetness * 0.055;
        self.audio.rain = self.rain;
        self.weather_env();
        if self.env.night > 0.5 && self.time < 0.1 {
            self.veh.headlights = true;
        }
        // ---- driving input (keyboard is digital: smooth it)
        let target = (inp.right as i32 - inp.left as i32) as f32;
        let rate = if target == 0.0 { 5.0 } else { 3.2 };
        self.steer += (target - self.steer).clamp(-rate * dt, rate * dt);
        let tt = if inp.up { 1.0 } else { 0.0 };
        self.throttle += (tt - self.throttle).clamp(-8.0 * dt, 4.0 * dt);
        let controls = Controls { throttle: if inp.up { self.throttle } else { 0.0 }, brake: if inp.down { 1.0 } else { 0.0 }, steer: self.steer, handbrake: inp.handbrake };
        // loose logs, benches and the like lying in the way are something for the wheels to climb
        self.debris.obstacles(&self.veh, &mut self.terrain.dyn_obst);
        self.veh.update(dt, &controls, &mut self.terrain);
        use crate::audio::{HIT_CRACK, HIT_GLASS, HIT_HOLLOW, HIT_KNOCK, HIT_METAL, HIT_SPLASH, HIT_STONE, HIT_THUD};
        use crate::world::PropKind;
        let ear = self.camera.pos;
        let near = |p: Vec3| 1.0 / (1.0 + (p - ear).length() * 0.09);
        // what a prop sounds like when it comes apart, and how much it slows eight tonnes of truck
        let breaks = |k: PropKind| -> (u8, f32, f32) {
            match k {
                PropKind::Fence | PropKind::Sign => (HIT_CRACK, 0.7, 50.0),
                PropKind::WoodPile => (HIT_KNOCK, 0.9, 480.0),
                PropKind::Barrel => (HIT_HOLLOW, 0.8, 25.0),
                PropKind::HayStack => (HIT_THUD, 0.6, 220.0),
                PropKind::Pole => (HIT_CRACK, 1.0, 190.0),
                PropKind::LampPost => (HIT_STONE, 1.0, 320.0),
                PropKind::Shed => (HIT_CRACK, 1.0, 900.0),
                PropKind::Greenhouse => (HIT_CRACK, 0.8, 160.0),
                _ => (HIT_THUD, 0.35, 10.0),
            }
        };
        // light structures the truck drives into come apart into loose, physical pieces
        let mut broke: Vec<(usize, Vec3, Option<(Vec3, Vec3, f32)>)> = Vec::new();
        for (bi, push) in self.veh.knocked.drain(..) {
            let b = self.terrain.world.boxes[bi];
            if b.half.x > 0.0 {
                broke.push((b.prop, push, Some((b.center, b.half, b.yaw))));
                // whatever else stood for the same thing is gone with it
                for o in self.terrain.world.boxes.iter_mut().filter(|o| o.prop == b.prop) {
                    o.half = Vec3::ZERO;
                }
                for o in self.terrain.world.cyls.iter_mut().filter(|o| o.prop as usize == b.prop && o.tree == u32::MAX) {
                    o.r = 0.0;
                }
            }
        }
        // walls that stand lose chips of their facing to a hard knock
        self.rubble_cd -= dt;
        for (prop, point, normal, speed) in self.veh.wall_hits.drain(..) {
            let p = self.terrain.world.props[prop];
            if let (Some(stuff), true) = (crate::debris::facing(&p), self.rubble_cd <= 0.0) {
                self.rubble_cd = 0.35;
                self.debris.rubble(&self.scene.debris_models, point, normal, speed, stuff);
                self.particles.impact_burst(point, normal * 2.0, (speed * 0.5).min(4.0));
                self.audio.hit(HIT_STONE, (speed / 8.0).min(1.0));
                if speed > 4.0 && stuff != crate::debris::Stuff::Wood {
                    // the panes above let go as well
                    self.particles.glass_burst(point + Vec3::Y * 1.2, normal * 2.0);
                    self.audio.hit(HIT_GLASS, 0.5);
                }
            }
        }
        for (ci, push) in self.veh.broken.drain(..) {
            let c = &mut self.terrain.world.cyls[ci];
            if c.r > 0.0 && c.prop != u32::MAX {
                c.r = 0.0;
                let prop = c.prop;
                let p = self.terrain.world.props[prop as usize];
                // a thing on posts: all its posts go, and it breaks as the flat thing it is
                let geo = crate::debris::breakable(&p).map(|_| {
                    let half = if p.kind == crate::world::PropKind::Town && (crate::town::T_SIGN..crate::town::T_SIGN + 4).contains(&p.variant) { Vec3::new(0.36, 1.3, 0.03) } else { Vec3::new(1.05, 1.1, 0.05) };
                    (p.pos + Vec3::Y * half.y, half, p.yaw)
                });
                if geo.is_some() {
                    for o in self.terrain.world.cyls.iter_mut().filter(|o| o.prop == prop) {
                        o.r = 0.0;
                    }
                }
                broke.push((prop as usize, push, geo));
            }
        }
        for (prop, push, geo) in broke {
            let p = self.terrain.world.props[prop];
            match (crate::debris::breakable(&p), geo) {
                (Some((stuff, _)), Some((c, h, yaw))) => {
                    self.debris.shatter_box(&self.scene.debris_models, c, h, yaw, push, stuff, &self.veh);
                    self.particles.impact_burst(c, push * 0.3, 3.0);
                }
                _ => self.debris.shatter(&self.scene.debris_models, &p, push, &self.veh),
            }
            self.scene.hide_prop(prop);
            let (kind, gain, mass) = breaks(p.kind);
            let hard = saturate(push.length() / 6.0);
            self.audio.hit(kind, gain * (0.45 + 0.55 * hard) * near(p.pos));
            if kind == HIT_CRACK {
                self.audio.hit(HIT_KNOCK, 0.5 * hard * near(p.pos));
            }
            // momentum goes into the wreckage
            self.veh.vel *= 1.0 - 0.8 * mass / (crate::vehicle::sp().mass + mass);
        }
        // ---- the trailer
        if inp.swap_vehicle && !self.trailer.hitched {
            // the other vehicle, set down where this one stands
            crate::vehicle::select(crate::vehicle::current() + 1);
            let (pos, yaw) = (self.veh.pos, self.veh.rot.to_euler(glam::EulerRot::YXZ).0);
            let lights = self.veh.headlights;
            self.veh = Vehicle::new(Vec3::new(pos.x, self.terrain.solid(pos.x, pos.z).0 + 1.2, pos.z), yaw);
            // the load belongs to the truck's bed: the van carries none, and the truck gets its own back
            self.debris.bodies.retain(|b| !b.cargo);
            if crate::vehicle::current() == 0 {
                let fresh = crate::debris::Debris::new(&self.scene.debris_models, &self.terrain.world);
                self.debris.bodies.extend(fresh.bodies.into_iter().filter(|b| b.cargo));
            }
            self.veh.headlights = lights;
            self.cam.dist = 12.0 * crate::vehicle::sp().size.max(0.6);
            self.say(crate::vehicle::sp().name);
        }
        if inp.hitch && electric {
            self.say("THIS CAR HAS NO TOW BAR");
        } else if inp.hitch {
            let was = self.trailer.hitched;
            if self.trailer.toggle(&self.veh) {
                self.say(if was { "TRAILER UNCOUPLED" } else { "TRAILER COUPLED" });
                self.audio.hit(HIT_METAL, 0.35);
            } else {
                self.say("BACK UP TO THE DRAWBAR FIRST");
            }
        }
        let was = self.trailer.hitched;
        self.trailer.update(dt, &self.veh, &mut self.terrain);
        if was && !self.trailer.hitched {
            self.say("THE COUPLING TORE LOOSE");
            self.audio.hit(HIT_METAL, 0.8);
        }
        // its weight comes back through the hitch
        self.veh.ext_force = if self.trailer.hitched { self.trailer.pull } else { Vec3::ZERO };
        self.veh.ext_at = self.veh.chassis_point(crate::trailer::HITCH);
        if inp.strap {
            let on = self.debris.toggle_straps(&self.veh);
            self.say(if on { "CARGO STRAPPED DOWN" } else { "CARGO STRAPS RELEASED" });
        }
        self.debris.update(dt, &self.veh, &self.terrain);
        // shoving a tractor or a car along costs the truck its speed
        if self.debris.shove > 0.0 {
            let k = self.debris.shove / (crate::vehicle::sp().mass + self.debris.shove);
            self.veh.vel *= 1.0 - k * (dt * 5.0).min(1.0);
        }
        self.mission_update(dt);
        // things knocking about: the loudest few each get a voice
        self.knock_cool -= dt;
        if self.knock_cool <= 0.0 && !self.debris.knocks.is_empty() {
            self.debris.knocks.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (s, mat, pos) in self.debris.knocks.iter().take(3) {
                self.audio.hit(*mat, s * 0.8 * near(*pos));
            }
            self.knock_cool = 0.045;
        }
        // thin trees that were hit hard go down
        let felled: Vec<(usize, Vec3)> = self.veh.felled.drain(..).collect();
        for (ci, push) in felled {
            let c = &mut self.terrain.world.cyls[ci];
            if c.r > 0.0 && c.tree != u32::MAX {
                let t = c.tree as usize;
                let at = Vec3::new(c.x, self.veh.pos.y, c.z);
                let r = c.r;
                c.r = 0.0;
                self.scene.fell_tree(t, push, r);
                self.audio.hit(HIT_CRACK, 1.0 * near(at));
            }
        }
        for (p, a, b, r) in self.scene.update_falling(dt, &self.terrain.world) {
            self.terrain.fallen.push((a, b, r.max(0.1)));
            self.particles.impact_burst(p + Vec3::Y * 0.5, Vec3::ZERO, 2.5);
            self.audio.hit(HIT_THUD, 0.9 * near(p));
            self.audio.hit(HIT_CRACK, 0.5 * near(p));
        }
        // crashes: dent the bodywork, break glass, throw debris
        let imps = self.veh.impacts.clone();
        for imp in &imps {
            // (only the truck's body is modelled to crumple; the Mazda takes the mechanical damage)
            let electric = crate::vehicle::sp().ch.electric;
            let res = if electric { crate::scene::DamageResult { shattered: Vec::new() } } else { self.scene.damage.deform(imp.point, imp.dir, imp.severity, imp.pole) };
            let wp = self.veh.chassis_point(imp.point);
            let mut glass = false;
            for c in res.shattered {
                let gp = self.veh.chassis_point(c);
                self.particles.glass_burst(gp, self.veh.vel);
                glass = true;
            }
            self.particles.impact_burst(wp, self.veh.vel, imp.severity * 0.4);
            let g = (imp.severity / 6.0).min(1.0);
            self.audio.hit(HIT_METAL, g * near(wp));
            if imp.pole && imp.severity > 1.5 {
                // timber takes the blow with a crack of its own
                self.audio.hit(HIT_CRACK, (g * 0.7) * near(wp));
            }
            if glass {
                self.audio.hit(HIT_GLASS, 0.8 * near(wp));
            }
            self.shake = (self.shake + imp.severity * 0.03).min(0.5);
        }
        // plunging into water
        let mut splash = 0.0f32;
        for (i, w) in self.veh.wheels.iter().enumerate() {
            if self.wet_prev[i] < 0.04 && w.water > 0.1 {
                splash = splash.max(saturate(self.veh.point_vel(w.hub).length() / 7.0));
            }
            self.wet_prev[i] = w.water;
        }
        if splash > 0.1 {
            self.audio.hit(HIT_SPLASH, splash * near(self.veh.pos));
        }
        // ---- village life
        self.npcs.update(dt, &self.veh, &self.terrain.world, self.camera.pos);
        self.wildlife.update(dt, self.veh.pos, self.veh.vel.length(), &self.terrain.world, self.camera.pos, self.env.night, self.rain);
        self.audio.bark = self.npcs.bark;
        self.audio.cluck = self.npcs.cluck;
        self.audio.chop_seq = self.npcs.chop_seq;
        self.audio.chop_gain = self.npcs.chop_gain;
        self.audio.night = self.env.night;
        let vc = Vec3::new(-122.0, self.camera.pos.y, 118.0);
        self.audio.village = 1.0 - smoothstep(35.0, 110.0, (self.camera.pos - vc).length());
        for (k, c) in self.chimneys.clone().iter().enumerate() {
            if (*c - self.camera.pos).length() < 220.0 {
                self.particles.chimney(*c, dt, k);
            }
        }
        // ---- particles
        self.particles.emit_from_vehicle(&self.veh, &self.terrain, dt);
        let wind = Vec3::new(self.env.wind_dir[0], 0.0, self.env.wind_dir[1]) * self.env.wind_strength;
        {
            // leaves come down under the birches and aspens, more of them in a breeze
            let cp = self.camera.pos;
            let leafy = self.terrain.world.detail_at(cp.x, cp.z)[2];
            if leafy > 0.15 && self.env.night < 0.9 {
                self.particles.leaves(cp, leafy, self.env.wind_strength, dt);
            }
        }
        if self.rain > 0.02 {
            self.particles.rain(self.camera.pos, wind, self.rain, dt);
            // rings on every puddle near the truck, mud washing off the bodywork
            for _ in 0..(self.rain * 14.0) as usize + 1 {
                let c = self.veh.pos + Vec3::new(self.wrng.sf() * 13.0, 0.0, self.wrng.sf() * 13.0);
                self.ripple.disturb(c.x, c.z, 0.13, -0.0011 * (0.5 + self.wrng.f()));
            }
            self.veh.dirt = (self.veh.dirt - self.rain * 0.0035 * dt).max(0.05);
            self.veh.mud_wet = (self.veh.mud_wet + self.rain * 0.2 * dt).min(1.0);
        }
        self.particles.update(dt, &self.terrain, wind);
        self.stir_water(dt);
        // lumps of mud stay where they land
        for (p, size) in self.particles.ground_hits.drain(..) {
            self.terrain.blob(p.x, p.z, (size * 1.9).max(0.06), size * 0.55);
        }
        // ---- camera
        self.camera = self.cam.update(dt, &self.veh, &self.terrain, (inp.mouse_dx, inp.mouse_dy), inp.scroll, aspect);
        if self.shake > 0.001 {
            // crash jolt
            let t = self.time * 47.0;
            self.camera.pos += Vec3::new(t.sin(), (t * 1.3).cos(), (t * 0.7).sin()) * self.shake * 0.25;
            self.shake *= (1.0 - 6.0 * dt).max(0.0);
        }
        if self.toast.1 > 0.0 {
            self.toast.1 -= dt;
        }
        // ---- audio parameters
        let v = &self.veh;
        let mut slip = 0.0f32;
        let mut mud = 0.0f32;
        let mut water = 0.0f32;
        for w in &v.wheels {
            if w.grounded {
                slip = slip.max(w.slip.abs() + w.slip_lat.abs() * 0.5);
                mud = mud.max(w.surface.mud * (0.3 + (w.slip.abs() * 0.3).min(1.0)));
            }
            water = water.max(saturate(w.water * 2.0) * (v.speed_fwd.abs() * 0.2 + w.slip.abs() * 0.1).min(1.0));
        }
        self.audio.rpm = v.rpm();
        self.audio.electric = crate::vehicle::sp().ch.electric;
        self.audio.motor = v.motor_w * 60.0 / std::f32::consts::TAU;
        self.audio.effort = (v.motor_t.abs() / crate::vehicle::sp().t_max).min(1.0);
        self.audio.load = v.engine_load;
        self.audio.slip = slip;
        self.audio.mud = mud;
        self.audio.water = water;
        self.audio.speed = v.speed_fwd.abs();
        self.audio.interior = if self.cam.mode == CamMode::Cabin { 1.0 } else { 0.0 };
    }

    pub fn render(&mut self, r: &mut Renderer, target: &wgpu::TextureView) {
        let q = r.quality;
        let (w, h) = r.size();
        self.camera.aspect = w as f32 / h as f32;
        let mut views = Views::new(self.camera, self.env.sun_dir, q.shadow_res, q.shadow_dist);
        // The two far shadow cascades change slowly: refresh them every 2nd / 4th frame and
        // reuse the previous map (with its own matrix) in between.
        if self.frame >= 4 && self.casc_sun.distance(self.env.sun_dir) < 1e-4 {
            for (c, (period, phase)) in [(2usize, (2u32, 0u32)), (3, (4, 1))] {
                if self.frame % period != phase {
                    let (vp, texel, center, radius) = self.casc_prev[c];
                    views.casc_vp[c] = vp;
                    views.casc_texel[c] = texel;
                    views.casc_center[c] = center;
                    views.casc_radius[c] = radius;
                    views.casc_update[c] = false;
                }
            }
        }
        for c in 0..4 {
            self.casc_prev[c] = (views.casc_vp[c], views.casc_texel[c], views.casc_center[c], views.casc_radius[c]);
        }
        self.casc_sun = self.env.sun_dir;
        self.dyns.clear();
        self.veh.render_parts(&self.scene.veh, &mut self.dyns);
        if let Some(anchor) = self.veh.winch {
            let hook = self.veh.hook();
            let d = anchor - hook;
            let len = d.length();
            let m = Mat4::from_translation(hook) * Mat4::from_quat(Quat::from_rotation_arc(Vec3::X, d / len)) * Mat4::from_scale(Vec3::new(len, 1.0, 1.0));
            self.dyns.push(Dyn { model: self.scene.cable, inst: Instance::new(m, [1.0, 1.0, 1.0, 0.0]), center: (hook + anchor) * 0.5, radius: len * 0.5 });
        }
        self.npcs.render(&self.scene.npc_models, &self.terrain, &mut self.dyns);
        self.wildlife.render(&self.scene.wild_models, &self.terrain, self.camera.pos, &mut self.dyns);
        self.debris.render(&self.scene.debris_models, &self.veh, &mut self.dyns);
        self.trailer.render(&self.trailer_models, &mut self.dyns);
        {
            let t = self.mission.target();
            let y = self.terrain.solid(t.x, t.y).0;
            let c = Vec3::new(t.x, y, t.y);
            self.dyns.push(Dyn { model: self.marker, inst: Instance::new(Mat4::from_translation(c), [1.0, 1.0, 1.0, 0.0]), center: c + Vec3::Y * 20.0, radius: 26.0 });
        }
        {
            let (models, dyns) = (self.clod_models, &mut self.dyns);
            let cam = self.camera.pos;
            self.particles.clods(|pos, axis, ang, size, col, seed| {
                if (pos - cam).length_squared() > 90.0 * 90.0 {
                    return;
                }
                let k = 0.8 + seed * 0.5;
                let m = Mat4::from_scale_rotation_translation(Vec3::new(size * k, size, size * (1.7 - k)) * 1.15, Quat::from_axis_angle(axis, ang), pos);
                let t = [col[0] / 0.19, col[1] / 0.125, col[2] / 0.072];
                dyns.push(Dyn { model: models[(seed * 2.999) as usize], inst: Instance::new(m, [2.1 * t[0], 1.6 * t[1], 1.15 * t[2], 0.0]), center: pos, radius: size * 1.4 });
            });
        }
        self.scene.sync_damage(r);
        self.debris.sync_straps(r, &self.scene.debris_models);
        self.scene.build(&views, &self.dyns, &mut self.lists);
        // the same scene, unculled, for the rays: what casts a shadow or is mirrored need not be on screen
        if let Some(reach) = r.rt_wants_scene() {
            let mut list = std::mem::take(&mut self.rt_list);
            self.scene.rt_instances(self.camera.pos, &self.dyns, &mut list, reach);
            if let Some(rt) = &mut r.rt {
                std::mem::swap(&mut rt.list, &mut list);
                rt.fresh = true;
            }
            self.rt_list = list;
        }
        if let Some(p) = &r.prof {
            self.prof_ms = p.ms;
        }
        self.particles.instances(&mut self.pinst);
        self.build_hud(w, h);
        let (lamps, ldir) = self.veh.lamps();
        let on = if self.veh.headlights { 1.0 } else { 0.0 };
        let inten = on * 26.0;
        let v = &self.veh;
        // street lamps come on at dusk. Every one that still stands lights the ground, near and far, and shows as glare.
        let dusk = smoothstep(0.12, 0.45, self.env.night);
        self.glow_tmp.clear();
        // (DIRT_DBG=L puts the street lamps out, to measure what they cost)
        r.lamps.on = if r.dbg.contains('L') { 0.0 } else { dusk };
        {
            let w = &self.terrain.world;
            for (i, l) in w.lamps.iter().enumerate().take(r.lamps.n) {
                let alive = w.cyls[l.1 as usize].r > 0.0;
                if alive != self.lamp_alive[i] {
                    // a lamp has gone down: the light round where it stood is made again without it
                    self.lamp_alive[i] = alive;
                    let rc = crate::lampmap::rect_of(l.0, LAMP_REACH);
                    let map = crate::lampmap::bake(&r.lamps, &self.lamp_alive, &w.height, &w.boxes, rc);
                    r.upload_lamp_light(rc[0] as u32, rc[1] as u32, (rc[2] - rc[0]) as u32, (rc[3] - rc[1]) as u32, &map);
                }
                // a tired lamp flickers
                let h = ((l.0.x * 1.7 + l.0.z * 2.3).sin() * 9631.7).fract().abs();
                let flick = if h > 0.86 { 0.55 + 0.45 * ((self.time * 23.0 + h * 50.0).sin() * (self.time * 7.1).sin()).abs() } else { 1.0 };
                r.lamps.col[i][3] = if alive { crate::lampmap::POWER * flick } else { 0.0 };
                if alive && dusk > 0.0 {
                    let c = r.lamps.col[i];
                    self.glow_tmp.push((l.0, [c[0], c[1], c[2]], 0.85, 3.2 * dusk * flick));
                }
            }
        }
        if dusk > 0.0 {
            for (i, l) in self.far_lights.iter().enumerate() {
                // the top lamp of the mast winks
                let wink = if i + 1 == self.far_lights.len() { (self.time * 2.6).sin().max(0.0).powi(4) } else { 1.0 };
                self.glow_tmp.push((l.0, l.1, l.2, l.3 * dusk * wink));
            }
        }
        // lit windows: near to, the window itself is seen; far off it is a spark
        let lit_w = 1.0 - saturate(self.env.sun_color.dot(Vec3::new(0.2126, 0.7152, 0.0722)) / 2.5);
        if lit_w > 0.02 {
            let cam = self.camera.pos;
            for (p, c) in &self.scene.window_lights {
                let far = smoothstep(45.0, 130.0, (*p - cam).length());
                if far > 0.0 {
                    self.glow_tmp.push((*p, *c, 0.5, 1.5 * lit_w * far));
                }
            }
        }
        // the place the job points to: a beacon that stands out by day as well
        {
            let t = self.mission.target();
            let y = self.terrain.solid(t.x, t.y).0;
            let pulse = 0.75 + 0.25 * (self.time * 2.2).sin();
            self.glow_tmp.push((Vec3::new(t.x, y + 7.0, t.y), [1.0, 0.55, 0.1], 0.9, (2.5 + 9.0 * (1.0 - dusk)) * pulse));
        }
        // the truck's own lamps dazzle when one looks into them
        if self.veh.headlights {
            let to_cam = (self.camera.pos - lamps[0]).normalize_or_zero();
            let facing = smoothstep(0.1, 0.9, to_cam.dot(ldir));
            for k in 0..2 {
                if v.lamp_ok[k] && facing > 0.0 {
                    self.glow_tmp.push((lamps[k] + ldir * 0.12, [1.0, 0.86, 0.66], 0.42, 2.2 * facing));
                }
            }
        }
        let n_glow = self.glow_tmp.len();
        crate::particles::Particles::glows(&mut self.pinst, &self.glow_tmp);
        let ex = FrameExtras {
            lamp_pos: [[lamps[0].x, lamps[0].y, lamps[0].z, if v.lamp_ok[0] { inten } else { 0.0 }], [lamps[1].x, lamps[1].y, lamps[1].z, if v.lamp_ok[1] { inten } else { 0.0 }]],
            lamp_dir: [[ldir.x, ldir.y, ldir.z, 0.80], [ldir.x, ldir.y, ldir.z, 0.80]],
            brake: if v.brake_out > 0.05 && !v.reversing || (v.reversing && v.throttle_out > 0.05) { 1.0 } else { 0.0 },
            reverse: if v.reversing { 1.0 } else { 0.0 },
            headlight: on * 8.0 * if v.lamp_ok[0] || v.lamp_ok[1] { 1.0 } else { 0.0 } + 0.02,
            veh_pos: v.chassis_point(Vec3::ZERO),
            time: self.time,
            frame: self.frame,
            weather: [self.rain, self.wetness, self.terrain.world.water_rise, self.overcast],
            veh_wade: [v.wade_y, v.wade_wet, crate::vehicle::current() as f32, 0.0],
        };
        r.extra.grass_enabled = self.grass_on;
        r.upload_deform(&mut self.terrain);
        r.upload_ripple(&mut self.ripple);
        let fx = FxInput { particles: &self.pinst, glows: n_glow, hud_verts: &self.hud.verts, hud_idx: &self.hud.idx };
        r.render(target, &views, &self.lists, &self.env, &ex, &fx);
        self.frame += 1;
    }

    /// Everything that moves through water makes waves and stirs up the bottom.
    fn stir_water(&mut self, dt: f32) {
        let v = &self.veh;
        let c = v.chassis_point(Vec3::ZERO);
        self.ripple.recenter(c.x, c.z);
        // impulses are expressed per simulation step
        let k = (dt * 60.0).min(3.0);
        for w in &v.wheels {
            if w.water < 0.03 {
                continue;
            }
            let hv = v.point_vel(w.hub);
            let h2 = Vec2::new(hv.x, hv.z);
            let sp = h2.length();
            let sub = saturate(w.water / 0.45);
            let spin = (w.omega * crate::vehicle::sp().wheel_r).abs();
            if sp > 0.15 {
                // a bow wave ahead, a trough behind
                let d = h2 / sp;
                let a = 0.00009 * sp.min(8.0) * sub * k;
                self.ripple.disturb(w.hub.x + d.x * 0.4, w.hub.z + d.y * 0.4, 0.45, a);
                self.ripple.disturb(w.hub.x - d.x * 0.4, w.hub.z - d.y * 0.4, 0.45, -a);
            }
            // a spinning or plunging tyre thrashes the water
            let churn = ((spin - sp).abs() + hv.y.abs() * 2.0).min(12.0);
            if churn > 0.4 {
                let (jx, jz, js) = (self.wrng.sf(), self.wrng.sf(), self.wrng.sf());
                self.ripple.disturb(w.hub.x + jx * 0.3, w.hub.z + jz * 0.3, 0.3, js * 0.00016 * churn * sub * k);
            }
            let s = &w.surface;
            let bottom = if w.grounded { s.mud + s.dirt * 0.55 + (s.grass + s.forest) * 0.3 } else { 0.0 };
            self.ripple.stir(w.hub.x, w.hub.z, 0.6, (0.03 * sp + 0.05 * churn) * bottom * sub * dt);
        }
        // the hull pushes water too once it is in deep enough
        for lp in [Vec3::new(3.3, 0.75, 0.0), Vec3::new(1.2, 0.6, 0.95), Vec3::new(1.2, 0.6, -0.95), Vec3::new(-2.4, 0.8, 0.95), Vec3::new(-2.4, 0.8, -0.95), Vec3::new(-3.9, 0.9, 0.0)] {
            let p = v.chassis_point(lp);
            if let Some(wl) = self.terrain.water(p.x, p.z) {
                let d = wl - p.y;
                if d > 0.0 {
                    let hv = v.point_vel(p);
                    let h2 = Vec2::new(hv.x, hv.z);
                    let sp = h2.length();
                    let sub = saturate(d / 0.4);
                    if sp > 0.15 {
                        let dir = h2 / sp;
                        let a = 0.00013 * sp.min(8.0) * sub * k;
                        self.ripple.disturb(p.x + dir.x * 0.55, p.z + dir.y * 0.55, 0.75, a);
                        self.ripple.disturb(p.x - dir.x * 0.55, p.z - dir.y * 0.55, 0.75, -a);
                    }
                    if hv.y.abs() > 0.3 {
                        self.ripple.disturb(p.x, p.z, 0.8, -hv.y.clamp(-4.0, 4.0) * 0.0005 * sub * k);
                    }
                }
            }
        }
        // floating and falling debris
        for (pos, vel, r) in self.debris.movers() {
            let s = vel.length();
            if s < 0.25 {
                continue;
            }
            if let Some(wl) = self.terrain.water(pos.x, pos.z) {
                if pos.y - r < wl && pos.y + r > wl - 0.4 {
                    let a = if vel.y.abs() > 0.5 { -vel.y.clamp(-5.0, 5.0) * 0.0009 } else { self.wrng.sf() * 0.0004 * s.min(5.0) };
                    self.ripple.disturb(pos.x, pos.z, (r * 0.9).clamp(0.2, 0.6), a * k);
                }
            }
        }
        // spray and flung mud landing in water
        for (n, (p, size)) in self.particles.water_hits.drain(..).enumerate() {
            if n < 48 {
                self.ripple.disturb(p.x, p.z, 0.17, -(0.0005 + size * 0.03).min(0.003));
            }
        }
        self.ripple.update(dt);
    }

    fn build_hud(&mut self, w: u32, h: u32) {
        let hud = &mut self.hud;
        hud.begin(w, h);
        if !self.show_hud {
            return;
        }
        let s = hud.s;
        let (wf, hf) = (w as f32, h as f32);
        let v = &self.veh;
        if !self.paused {
            // ---------------- current job (top centre): what, how far, which way
            {
                let t = self.mission.target();
                let to = t - Vec2::new(v.pos.x, v.pos.z);
                let dist = to.length();
                let label = self.mission.text();
                let tw = hud.text_width(14.0 * s, &label);
                let pw = tw + 150.0 * s;
                let (px, py) = (wf * 0.5 - pw * 0.5, 16.0 * s);
                hud.panel(px, py, pw, 40.0 * s, 8.0 * s, [0, 0, 0, 120]);
                hud.text(px + 52.0 * s, py + 13.0 * s, 14.0 * s, [240, 238, 230, 255], &label);
                hud.text_right(px + pw - 14.0 * s, py + 13.0 * s, 14.0 * s, AMBER, &format!("{:.0} M", dist));
                // arrow: bearing of the place relative to where the camera looks
                let f = Vec2::new(self.camera.dir.x, self.camera.dir.z).normalize_or(Vec2::X);
                let rt = Vec2::new(-f.y, f.x);
                let a = to.dot(rt).atan2(to.dot(f));
                let (cx, cy, r) = (px + 26.0 * s, py + 20.0 * s, 12.0 * s);
                let tip = (cx + a.sin() * r, cy - a.cos() * r);
                let l = (cx + (a + 2.5).sin() * r, cy - (a + 2.5).cos() * r);
                let rr = (cx + (a - 2.5).sin() * r, cy - (a - 2.5).cos() * r);
                hud.quad([tip, l, (cx, cy), rr], AMBER);
                if self.mission.runs > 0 {
                    hud.text_center(wf * 0.5, py + 48.0 * s, 11.0 * s, DIM, &format!("JOBS DONE {}   CARGO DELIVERED {} OF {}", self.mission.runs, self.mission.delivered, self.mission.loaded));
                }
            }
            // ---------------- gauge cluster (bottom left)
            let (cx, cy, rad) = (150.0 * s, hf - 150.0 * s, 96.0 * s);
            let a0 = 0.75 * std::f32::consts::PI;
            let sweep = 1.5 * std::f32::consts::PI;
            hud.arc(cx, cy, rad, a0, a0 + sweep, 15.0 * s, [0, 0, 0, 120]);
            hud.arc(cx, cy, rad, a0 + sweep * 0.86, a0 + sweep, 15.0 * s, [150, 30, 20, 140]);
            // (the electric car shows power instead of revolutions: green while it charges)
            let electric = crate::vehicle::sp().ch.electric;
            let rf = if electric { saturate(v.power.abs() / 212.0e3) } else { saturate(v.rpm() / 2650.0) };
            let col = if electric && v.power < 0.0 { GREEN } else if rf > 0.86 { RED } else { [235, 232, 220, 235] };
            hud.arc(cx, cy, rad, a0, a0 + sweep * rf, 9.0 * s, col);
            for k in 0..=8 {
                let a = a0 + sweep * k as f32 / 8.0;
                let (sn, cs) = a.sin_cos();
                hud.line(cx + cs * (rad + 11.0 * s), cy + sn * (rad + 11.0 * s), cx + cs * (rad + 17.0 * s), cy + sn * (rad + 17.0 * s), 2.0 * s, DIM);
            }
            let spd = format!("{:.0}", v.speed_kmh().abs());
            hud.text_center(cx, cy - 26.0 * s, 46.0 * s, WHITE, &spd);
            hud.text_center(cx, cy + 32.0 * s, 12.0 * s, DIM, "KM/H");
            hud.text_center(cx, cy + 58.0 * s, 20.0 * s, AMBER, &v.gear_label());
            hud.text_center(cx, cy - 58.0 * s, 10.0 * s, DIM, &if electric { format!("{:.0} KW", v.power / 1000.0) } else { "RPM X1000".to_string() });
            // ---------------- drivetrain indicators
            let mut x = 275.0 * s;
            let y = hf - 92.0 * s;
            let mut pill = |hud: &mut Hud, label: &str, on: bool, col: Color| {
                let tw = hud.text_width(13.0 * s, label);
                let pw = tw + 22.0 * s;
                hud.panel(x, y, pw, 30.0 * s, 6.0 * s, if on { [col[0], col[1], col[2], 235] } else { [0, 0, 0, 110] });
                hud.text(x + 11.0 * s, y + 8.5 * s, 13.0 * s, if on { [18, 16, 12, 255] } else { DIM }, label);
                x += pw + 8.0 * s;
            };
            if electric {
                pill(hud, &format!("BATTERY {:.0}%", v.soc * 100.0), v.soc < 0.2, AMBER);
                let on = v.gen_rpm > 600.0;
                pill(hud, &if on { format!("GENERATOR {:.0} KW", v.gen_w / 1000.0) } else { "GENERATOR OFF".to_string() }, on, GREEN);
                pill(hud, if v.esp { "ESP" } else { "ESP OFF" }, !v.esp || v.esp_act > 0.0, AMBER);
            } else {
                pill(hud, "4WD", v.awd, GREEN);
                pill(hud, "DIFF LOCK", v.diff_lock, AMBER);
                pill(hud, "LOW", v.mode == DriveMode::Low, AMBER);
            }
            pill(hud, "LIGHTS", v.headlights, [200, 220, 255, 255]);
            if v.winch.is_some() {
                pill(hud, "WINCH", true, RED);
            }
            if !electric {
                pill(hud, if self.debris.strapped { "CARGO STRAPPED" } else { "CARGO LOOSE" }, self.debris.strapped, GREEN);
            }
            let clog = v.wheels.iter().map(|w| w.clog).sum::<f32>() / v.wheels.len() as f32;
            if clog > 0.55 {
                pill(hud, "TREAD CLOGGED", true, AMBER);
            }
            if self.trailer.hitched {
                pill(hud, "TRAILER", true, GREEN);
            } else if !electric && self.trailer.gap(v) < 2.2 {
                pill(hud, "J: COUPLE TRAILER", true, AMBER);
            }
            if self.rain > 0.1 {
                pill(hud, "RAIN", true, [150, 190, 235, 255]);
            }
            if v.flood > 0.5 {
                pill(hud, "WATER IN INTAKE", true, RED);
            }
            // ---------------- wheel traction display
            let (bx, by) = (290.0 * s, hf - 196.0 * s);
            hud.panel(bx - 14.0 * s, by - 44.0 * s, 118.0 * s, 124.0 * s, 6.0 * s, [0, 0, 0, 100]);
            hud.rect(bx + 43.0 * s, by - 26.0 * s, 4.0 * s, 88.0 * s, [200, 200, 190, 90]);
            let two_axles = crate::vehicle::sp().axles[2] == crate::vehicle::sp().axles[1];
            for (i, wl) in v.wheels.iter().enumerate() {
                if i > 3 && two_axles {
                    break;
                }
                let front = i < 2;
                let left = i % 2 == 0;
                let wx = bx + if left { 0.0 } else { 70.0 * s };
                let wy = by + [-38.0, 10.0, 44.0][i / 2] * s;
                let slip = saturate(wl.slip.abs() / 4.0);
                let c: Color = if !wl.grounded {
                    [90, 90, 90, 160]
                } else {
                    [lerp(200.0, 255.0, slip) as u8, lerp(205.0, 90.0, slip) as u8, lerp(190.0, 30.0, slip) as u8, 235]
                };
                hud.panel(wx, wy, 20.0 * s, 26.0 * s, 4.0 * s, c);
                // sink depth marker
                let sink = saturate(wl.surface.sunk / 0.5);
                if wl.grounded && sink > 0.03 {
                    hud.rect(wx, wy + 26.0 * s * (1.0 - sink), 20.0 * s, 26.0 * s * sink, [70, 45, 25, 230]);
                }
                let _ = front;
            }
            for dy in [-27.0f32, 21.0, 55.0].into_iter().take(if two_axles { 2 } else { 3 }) {
                hud.rect(bx + 20.0 * s, by + dy * s, 50.0 * s, 3.0 * s, if v.diff_lock { AMBER } else { [200, 200, 190, 90] });
            }
            // damage read-out
            if v.body_damage > 0.02 || v.engine_health < 0.99 {
                let eh = (v.engine_health * 100.0) as i32;
                let col = if v.engine_health < 0.5 { RED } else { AMBER };
                hud.text_shadow(bx + 118.0 * s, by - 40.0 * s, 11.0 * s, col, &format!("ENGINE {eh}%"));
                hud.text_shadow(bx + 118.0 * s, by - 20.0 * s, 11.0 * s, DIM, &format!("BODY DAMAGE {:.0}%   B: REPAIR", v.body_damage * 100.0));
                if v.radiator_leak > 0.15 {
                    hud.text_shadow(bx + 118.0 * s, by, 11.0 * s, RED, "RADIATOR LEAKING");
                }
            }
            // ---------------- clock, fps
            let hh = self.hour.floor() as i32;
            let mm = ((self.hour - hh as f32) * 60.0) as i32;
            hud.text_shadow(28.0 * s, 26.0 * s, 15.0 * s, WHITE, &format!("{:02}:{:02}", hh, mm));
            hud.text_shadow(28.0 * s, 52.0 * s, 10.0 * s, DIM, &format!("{:.0} FPS", self.fps));
            // ---------------- hints
            if v.stuck_time > 1.5 {
                let a = (saturate(v.stuck_time - 1.5) * 255.0) as u8;
                let msg = if electric {
                    if v.esp { "STUCK?  PRESS F TO SWITCH ESP OFF" } else { "PRESS X TO WINCH TO A TREE  -  R TO RECOVER" }
                } else if !v.awd {
                    "STUCK?  PRESS G FOR ALL-WHEEL DRIVE"
                } else if !v.diff_lock {
                    "STILL SPINNING?  PRESS F TO LOCK THE DIFFERENTIALS"
                } else if v.mode != DriveMode::Low {
                    "PRESS Q FOR LOW RANGE  -  X TO WINCH TO A TREE"
                } else {
                    "ROCK IT BACK AND FORTH, OR PRESS X TO WINCH  -  R TO RECOVER"
                };
                let tw = hud.text_width(15.0 * s, msg);
                hud.panel(wf * 0.5 - tw * 0.5 - 18.0 * s, 92.0 * s, tw + 36.0 * s, 38.0 * s, 8.0 * s, [0, 0, 0, (a as f32 * 0.5) as u8]);
                hud.text_center(wf * 0.5, 104.0 * s, 15.0 * s, [255, 176, 46, a], msg);
            }
            if self.show_prof {
                // GPU time of each stage of the frame (F3)
                let (x, mut y) = (16.0 * s, hf * 0.34);
                hud.panel(x - 8.0 * s, y - 8.0 * s, 250.0 * s, (crate::render::PROF_STAGES.len() as f32 * 18.0 + 30.0) * s, 6.0 * s, [0, 0, 0, 140]);
                hud.text(x, y, 12.0 * s, AMBER, "GPU MS PER STAGE");
                y += 20.0 * s;
                for (name, ms) in crate::render::PROF_STAGES.iter().zip(self.prof_ms.iter()) {
                    hud.text(x, y, 12.0 * s, [240, 238, 230, 255], &name.to_uppercase());
                    hud.text_right(x + 234.0 * s, y, 12.0 * s, [240, 238, 230, 255], &format!("{ms:.1}"));
                    y += 18.0 * s;
                }
            }
            if self.toast.1 > 0.0 {
                let a = (saturate(self.toast.1 / 0.4) * 255.0) as u8;
                hud.text_center(wf * 0.5, hf - 120.0 * s, 17.0 * s, [240, 238, 230, a], &self.toast.0.clone());
            }
            if self.intro < 7.0 {
                let a = (saturate(self.intro / 1.0) * saturate((7.0 - self.intro) / 1.5) * 255.0) as u8;
                hud.text_center(wf * 0.5, hf * 0.2, 64.0 * s, [240, 238, 230, a], "DIRT RUNNER");
                hud.text_center(wf * 0.5, hf * 0.2 + 84.0 * s, 13.0 * s, [240, 238, 230, (a as f32 * 0.8) as u8], "A N   O F F - R O A D   D R I V I N G   S I M U L A T O R");
            }
            if self.show_help {
                let mut lines = [
                    ("W / S", "THROTTLE / BRAKE - REVERSE"),
                    ("A / D", "STEER"),
                    ("SPACE", "HANDBRAKE"),
                    ("G", "ALL-WHEEL DRIVE"),
                    ("F", "DIFF LOCK"),
                    ("Q / E", "LOW - AUTO - HIGH"),
                    ("X", "WINCH TO TREE"),
                    ("C", "CAMERA"),
                    ("L", "HEADLIGHTS"),
                    ("T / Y", "TIME OF DAY"),
                    ("R", "RECOVER"),
                    ("B", "REPAIR"),
                    ("U", "STRAP / RELEASE CARGO"),
                    ("J", "COUPLE / UNCOUPLE TRAILER"),
                    ("N", "RAIN ON / OFF"),
                    ("V", "NEXT VEHICLE"),
                    ("H", "HIDE HELP"),
                ];
                if electric {
                    lines[3].1 = "(REAR-WHEEL DRIVE ONLY)";
                    lines[4].1 = "ESP ON / OFF";
                    lines[5].1 = "BATTERY FIRST - HYBRID";
                    lines[13].1 = "(NO TOW BAR)";
                }
                let lh = 23.0 * s;
                let x0 = wf - 380.0 * s;
                let y0 = hf - 40.0 * s - lh * lines.len() as f32;
                hud.panel(x0 - 18.0 * s, y0 - 14.0 * s, 372.0 * s, lh * lines.len() as f32 + 24.0 * s, 8.0 * s, [0, 0, 0, 95]);
                for (i, (k, d)) in lines.iter().enumerate() {
                    hud.text(x0, y0 + i as f32 * lh, 11.5 * s, AMBER, k);
                    hud.text(x0 + 84.0 * s, y0 + i as f32 * lh, 11.5 * s, WHITE, d);
                }
            }
        } else {
            // ---------------- pause menu
            hud.rect(0.0, 0.0, wf, hf, [6, 8, 6, 150]);
            hud.text_center(wf * 0.5, hf * 0.16, 84.0 * s, WHITE, "DIRT RUNNER");
            hud.text_center(wf * 0.5, hf * 0.16 + 108.0 * s, 13.0 * s, DIM, "O F F - R O A D   D R I V I N G   S I M U L A T O R");
            let y0 = hf * 0.42;
            for (i, item) in MENU.iter().enumerate() {
                let sel = i == self.menu_sel;
                let label = if i == 3 {
                    format!("TIME OF DAY   < {:02}:00 >", self.hour.floor() as i32)
                } else if i == 5 {
                    format!("RENDER SCALE   < {:.0}% >", self.render_scale * 100.0)
                } else {
                    item.to_string()
                };
                let y = y0 + i as f32 * 52.0 * s;
                if sel {
                    let tw = hud.text_width(22.0 * s, &label);
                    hud.panel(wf * 0.5 - tw * 0.5 - 26.0 * s, y - 12.0 * s, tw + 52.0 * s, 46.0 * s, 10.0 * s, [255, 176, 46, 230]);
                    let x = wf * 0.5 - tw * 0.5;
                    hud.text(x, y, 22.0 * s, [20, 16, 10, 255], &label);
                } else {
                    hud.text_center(wf * 0.5, y, 22.0 * s, WHITE, &label);
                }
            }
            hud.text_center(wf * 0.5, hf - 70.0 * s, 12.0 * s, DIM, "W / S  SELECT     ENTER  CONFIRM     ESC  RESUME     T / Y  TIME");
        }
    }

    /// One-line telemetry for scripted test runs.
    pub fn telemetry(&self) -> String {
        let v = &self.veh;
        let f = v.forward();
        let mut s = format!(
            "t={:5.2} pos=({:7.2},{:6.2},{:7.2}) v={:5.2}m/s rpm={:4.0} gear={} pitch={:5.1} roll={:5.1} belly={:.2} dmg={:.2} eng={:.2} |",
            self.time,
            v.pos.x,
            v.pos.y,
            v.pos.z,
            v.speed_fwd,
            v.rpm(),
            v.gear_label(),
            f.y.asin().to_degrees(),
            v.right().y.asin().to_degrees(),
            v.belly,
            v.body_damage,
            v.engine_health
        );
        if crate::vehicle::sp().ch.electric {
            s += &format!(" P={:.0}kW T={:.0}Nm soc={:.3} gen={:.0}kW yaw={:.2} steer={:.3} esp={:.1} |", v.power / 1000.0, v.motor_t, v.soc, v.gen_w / 1000.0, v.ang.y, v.steer_angle, v.esp_act);
        }
        if std::env::var("DIRT_DBG_CARGO").is_ok() {
            let inv = v.rot.inverse();
            for b in self.debris.bodies.iter().filter(|b| b.cargo).take(8) {
                let l = inv * (b.pos - v.pos) + crate::vehicle::sp().com;
                s += &format!(" <{:.2},{:.2},{:.2}|v{:.1}>", l.x, l.y, l.z, b.vel.length());
            }
        }
        s += &format!(" job={}:{:.0}m", match self.mission.stage { Stage::Deliver(p) => p as i32, Stage::Fetch => -1 }, (self.mission.target() - Vec2::new(v.pos.x, v.pos.z)).length());
        s += &format!(" fallen={}", self.terrain.fallen.len());
        s += &format!(" trl={}{:.1}/{:.0}N", if self.trailer.hitched { "H" } else { "-" }, self.trailer.gap(v), self.trailer.pull.length());
        s += &format!(" wave={:.3} parts={}", self.ripple.peak(), self.particles.list.len());
        s += &format!(" cargo={}/{} bodies={}", self.debris.cargo_in_bed(v), self.debris.bodies.iter().filter(|b| b.cargo).count(), self.debris.bodies.len());
        for w in &v.wheels {
            s += &format!(" [c={:.2} N={:5.0} w={:5.1} s={:5.2} sink={:.2} mud={:.1} clog={:.2}{}]", w.comp, w.load, w.omega, w.slip, w.surface.sunk, w.surface.mud, w.clog, if w.grounded { "" } else { " AIR" });
        }
        s
    }
}

pub fn world_to_vec2(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

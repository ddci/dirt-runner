//! DIRT RUNNER - an off-road driving simulator on its own small engine.
#![allow(dead_code)]
mod audio;
mod camera;
mod car_mesh;
mod debris;
mod env;
mod ez60;
mod game;
mod glow;
mod hud;
mod lampmap;
mod mesh;
mod npc;
mod particles;
mod props;
mod props2;
mod render;
mod render_fx;
mod ripple;
mod rt;
mod scan;
mod scan_gen;
mod scene;
mod terrain;
mod trailer;
mod texgen;
mod town;
mod town_bld;
mod town_mesh;
mod town_props;
mod trees;
mod util;
mod van_mesh;
mod vehicle;
mod vehicle_mesh;
mod wildlife;
mod world;

use game::{Game, InputState};
use glam::Vec3;
use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, ElementState, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

pub struct Args {
    pub shot: Option<String>,
    pub width: u32,
    pub height: u32,
    pub quality: String,
    pub hour: f32,
    pub cam: Option<[f32; 5]>,
    pub script: Option<String>,
    pub tp: Option<[f32; 3]>,
    pub awd: bool,
    /// start with this much mud on the truck: (amount, wetness)
    pub dirt: Option<[f32; 2]>,
    /// start in settled rain of this strength (0..1)
    pub rain: Option<f32>,
    /// start with the trailer coupled
    pub trailer: bool,
    pub lock: bool,
    pub low: bool,
    pub telemetry: bool,
    pub windowed: bool,
    pub vsync: bool,
    pub mute: bool,
    pub orbit: Option<[f32; 3]>,
    pub cam_mode: u32,
    pub lights: bool,
    pub no_hud: bool,
    pub auto_speed: f32,
    pub bench: u32,
    pub scale: f32,
    pub q_over: [Option<u32>; 3],
    /// hardware ray tracing: auto | off | low | high
    pub rt: String,
    /// 0 = full ray tracing; 1 = traced sun shadows only
    pub rt_shadows_only: bool,
    pub vehicle: usize,
    pub debug_view: u32,
    pub gpu_prof: bool,
}

fn parse_args() -> Args {
    let mut a = Args {
        shot: None,
        width: 1600,
        height: 900,
        quality: "auto".into(),
        hour: 15.6,
        cam: None,
        script: None,
        tp: None,
        awd: false,
        dirt: None,
        rain: None,
        trailer: false,
        lock: false,
        low: false,
        telemetry: false,
        windowed: false,
        vsync: true,
        mute: false,
        orbit: None,
        cam_mode: 0,
        lights: false,
        no_hud: false,
        auto_speed: 6.0,
        bench: 0,
        scale: 0.0,
        q_over: [None; 3],
        rt: "auto".into(),
        rt_shadows_only: false,
        vehicle: 0,
        debug_view: 0,
        gpu_prof: false,
    };
    let v: Vec<String> = std::env::args().collect();
    let floats = |s: &str| -> Vec<f32> { s.split(',').filter_map(|x| x.trim().parse().ok()).collect() };
    let mut i = 1;
    while i < v.len() {
        let next = v.get(i + 1).cloned().unwrap_or_default();
        let mut used = true;
        match v[i].as_str() {
            "--shot" => a.shot = Some(next),
            "--size" => {
                let mut p = next.split('x');
                a.width = p.next().and_then(|x| x.parse().ok()).unwrap_or(1600);
                a.height = p.next().and_then(|x| x.parse().ok()).unwrap_or(900);
            }
            "--quality" => a.quality = next,
            "--rt" => a.rt = next,
            "--vehicle" => a.vehicle = match next.as_str() { "van" => 1, "mazda" | "ez60" => 2, _ => 0 },
            "--debug-view" => a.debug_view = next.parse().unwrap_or(0),
            "--hour" => a.hour = next.parse().unwrap_or(7.6),
            "--script" => a.script = Some(next),
            "--cam" => {
                let f = floats(&next);
                if f.len() == 5 {
                    a.cam = Some([f[0], f[1], f[2], f[3], f[4]]);
                }
            }
            "--tp" => {
                let f = floats(&next);
                if f.len() == 3 {
                    a.tp = Some([f[0], f[1], f[2]]);
                }
            }
            "--orbit" => {
                let f = floats(&next);
                if f.len() == 3 {
                    a.orbit = Some([f[0], f[1], f[2]]);
                }
            }
            "--cam-mode" => a.cam_mode = next.parse().unwrap_or(0),
            "--auto-speed" => a.auto_speed = next.parse().unwrap_or(6.0),
            "--rain" => a.rain = next.parse().ok(),
            "--trailer" => {
                a.trailer = true;
                used = false;
            }
            "--dirt" => {
                let f = floats(&next);
                if f.len() == 2 {
                    a.dirt = Some([f[0], f[1]]);
                }
            }
            "--bench" => a.bench = next.parse().unwrap_or(120),
            "--scale" => a.scale = next.parse().unwrap_or(1.0),
            "--grass" => a.q_over[0] = next.parse().ok(),
            "--clip" => a.q_over[1] = next.parse().ok(),
            "--shadow" => a.q_over[2] = next.parse().ok(),
            _ => {
                used = false;
                match v[i].as_str() {
                    "--awd" => a.awd = true,
                    "--lock" => a.lock = true,
                    "--low" => a.low = true,
                    "--telemetry" => a.telemetry = true,
                    "--windowed" => a.windowed = true,
                    "--novsync" => a.vsync = false,
                    "--mute" => a.mute = true,
                    "--rt-shadows-only" => a.rt_shadows_only = true,
                    "--rt-reflections" => render::RT_REFLECT.store(true, std::sync::atomic::Ordering::Relaxed),
                    "--gpu-prof" => a.gpu_prof = true,
                    "--lights" => a.lights = true,
                    "--nohud" => a.no_hud = true,
                    "--help" | "-h" => {
                        println!("DIRT RUNNER\n  --windowed            run in a window instead of borderless fullscreen\n  --size WxH            window size\n  --quality low|medium|high|ultra   (default: high on discrete GPUs, medium otherwise)\n  --vehicle truck|van|mazda   which one to start in (V swaps in the game)\n  --rt auto|off|mirrors|low|high  hardware ray tracing: reflections; low/high add sun shadows and bounce light (K in game)\n  --rt-reflections      experimental: mirror rays in the surface shaders (slow on Apple GPUs)\n  --debug-view 1..9     show one ingredient of the shading (F2 in game)\n  --gpu-prof            with --bench: GPU time of each stage of the frame\n  --scale 0.5..1.0      internal render resolution (also in the pause menu)\n  --hour H              time of day (0-24)\n  --novsync             uncapped frame rate\n  --mute                no audio\n  --shot file.png       render one frame off-screen and exit (with --script for scripted drives)");
                        std::process::exit(0);
                    }
                    _ => {}
                }
            }
        }
        i += if used { 2 } else { 1 };
    }
    a
}

/// Create the wgpu instance. `--backend vulkan|dx12|metal` forces one; otherwise all are tried.
pub fn make_instance() -> wgpu::Instance {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    let args: Vec<String> = std::env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--backend") {
        desc.backends = match args.get(i + 1).map(|s| s.as_str()) {
            Some("dx12") => wgpu::Backends::DX12,
            Some("vulkan") => wgpu::Backends::VULKAN,
            Some("metal") => wgpu::Backends::METAL,
            _ => wgpu::Backends::all(),
        };
    } else if cfg!(windows) {
        desc.backends = wgpu::Backends::VULKAN | wgpu::Backends::DX12;
    }
    wgpu::Instance::new(desc)
}

pub async fn create_device(instance: &wgpu::Instance, surface: Option<&wgpu::Surface<'_>>, want_rt: bool) -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    // Prefer Vulkan when several backends expose the same GPU (Windows): enumerate and rank.
    let mut adapters = instance.enumerate_adapters(wgpu::Backends::all()).await;
    adapters.retain(|a| surface.is_none_or(|s| a.is_surface_supported(s)));
    let rank = |a: &wgpu::Adapter| -> i32 {
        let info = a.get_info();
        let ty = match info.device_type {
            wgpu::DeviceType::DiscreteGpu => 0,
            wgpu::DeviceType::IntegratedGpu => 10,
            _ => 20,
        };
        let be = match info.backend {
            wgpu::Backend::Vulkan | wgpu::Backend::Metal => 0,
            wgpu::Backend::Dx12 => 1,
            _ => 5,
        };
        ty + be
    };
    adapters.sort_by_key(rank);
    let adapter = match adapters.into_iter().next() {
        Some(a) => a,
        None => instance
            .request_adapter(&wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, force_fallback_adapter: false, compatible_surface: surface, apply_limit_buckets: false })
            .await
            .expect("no suitable GPU adapter found"),
    };
    let info = adapter.get_info();
    eprintln!("gpu: {} ({:?})", info.name, info.backend);
    let want = wgpu::Features::FLOAT32_FILTERABLE | wgpu::Features::TEXTURE_FORMAT_16BIT_NORM;
    let missing = want - adapter.features();
    if !missing.is_empty() {
        panic!("GPU is missing required features: {missing:?}");
    }
    let mut limits = wgpu::Limits::default();
    limits.max_texture_dimension_2d = 8192;
    // the post pass and the traced passes bind a few more textures than the default sixteen per stage
    limits.max_sampled_textures_per_shader_stage = adapter.limits().max_sampled_textures_per_shader_stage.clamp(16, 24);
    // optional extras: GPU timing, and hardware ray tracing through (still experimental) ray queries
    let mut want = want | (adapter.features() & wgpu::Features::TIMESTAMP_QUERY);
    let rt = want_rt && adapter.features().contains(wgpu::Features::EXPERIMENTAL_RAY_QUERY);
    if rt {
        want |= wgpu::Features::EXPERIMENTAL_RAY_QUERY;
        let al = adapter.limits();
        limits.max_blas_primitive_count = al.max_blas_primitive_count;
        limits.max_blas_geometry_count = al.max_blas_geometry_count;
        limits.max_tlas_instance_count = al.max_tlas_instance_count;
        limits.max_acceleration_structures_per_shader_stage = al.max_acceleration_structures_per_shader_stage;
        limits.max_buffers_and_acceleration_structures_per_shader_stage = al.max_buffers_and_acceleration_structures_per_shader_stage;
    }
    // SAFETY: the only experimental feature asked for is ray queries, used exactly as documented; it can
    // be switched off with `--rt off`.
    let experimental = if rt { unsafe { wgpu::ExperimentalFeatures::enabled() } } else { wgpu::ExperimentalFeatures::disabled() };
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor { label: Some("dirtrunner"), required_features: want, required_limits: limits, experimental_features: experimental, ..Default::default() })
        .await
        .expect("failed to create device");
    (adapter, device, queue)
}

/// Which ray tracing mode to start in (0 off, 1 a quarter of the pixels per frame, 2 every pixel).
/// Ray tracing starts switched off: it costs a quarter of the frame rate for a difference most scenes
/// barely show. Where the hardware has it (see `want_rt`), K turns it on in the game.
fn rt_mode(args: &Args, _adapter: &wgpu::Adapter) -> u32 {
    match args.rt.as_str() {
        "low" => 1,
        "high" => 2,
        _ => 0,
    }
}

/// Should the (experimental) ray query feature be requested from the device at all?
fn want_rt(args: &Args) -> bool {
    match args.rt.as_str() {
        "off" => false,
        "low" | "high" | "mirrors" => true,
        _ => cfg!(all(target_os = "macos", target_arch = "aarch64")),
    }
}

/// Apply the command-line rendering switches that are not part of a quality preset.
fn apply_render_args(r: &mut render::Renderer, args: &Args, adapter: &wgpu::Adapter) {
    let mode = rt_mode(args, adapter);
    // Reflections on water, glass and polished metal are traced wherever the hardware does it well
    // (Apple M3 and later, where it has been measured); elsewhere they have to be asked for.
    let info = adapter.get_info();
    let apple_gen = info.name.split("Apple M").nth(1).and_then(|r| r.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse::<u32>().ok()).unwrap_or(0);
    let mirrors = match args.rt.as_str() {
        "mirrors" | "low" | "high" => true,
        "auto" => info.backend == wgpu::Backend::Metal && apple_gen >= 3,
        _ => false,
    };
    if let Some(rt) = &mut r.rt {
        rt.mode = mode;
        rt.mirrors = mirrors;
        rt.gi = !args.rt_shadows_only;
    }
    if r.rt.is_some() {
        eprintln!("ray-traced reflections: {}", if mirrors { "on" } else { "off" });
    }
    eprintln!("ray tracing: {}", match (r.rt.is_some(), mode) {
        (false, _) => "not supported by this GPU / driver (or --rt off)",
        (true, 0) => "available, off (K or --rt low|high turns it on)",
        (true, 1) => "on, low (a quarter of the pixels traced per frame)",
        _ => "on, high (every pixel traced every frame)",
    });
    r.debug_view = args.debug_view.min(render::DEBUG_VIEWS.len() as u32 - 1);
    if let Some(p) = &mut r.prof {
        p.on = args.gpu_prof;
    }
}

/// Pick render settings. With no explicit `--quality`, laptops and integrated GPUs get the
/// medium preset and a reduced internal resolution; discrete cards get the high preset.
fn make_quality(args: &Args, budget: Option<f32>, size: (u32, u32)) -> render::Quality {
    // `budget` is how many pixels the GPU can comfortably shade; None = a desktop card, no limit
    let name = if args.quality == "auto" {
        match budget {
            None => "high",
            Some(b) if b < 1.5e6 => "low",
            Some(_) => "medium",
        }
    } else {
        args.quality.as_str()
    };
    let mut q = render::Quality::preset(name);
    if let (Some(b), true) = (budget, args.scale <= 0.0) {
        let px = (size.0 as f32 * size.1 as f32).max(1.0);
        q.render_scale = (b / px).sqrt().clamp(0.5, 1.0);
    }
    if let Some(v) = args.q_over[0] {
        q.grass_n = v;
    }
    if let Some(v) = args.q_over[1] {
        q.clip_n = v;
    }
    if let Some(v) = args.q_over[2] {
        q.shadow_res = v;
    }
    if args.scale > 0.0 {
        q.render_scale = args.scale.clamp(0.25, 2.0);
    }
    q
}

fn apply_test_args(game: &mut Game, args: &Args) {
    if args.vehicle != crate::vehicle::current() {
        // (the same path the V key takes)
        for _ in 0..args.vehicle {
            let mut inp = game::InputState::default();
            inp.swap_vehicle = true;
            game.update(1.0 / 240.0, &inp, 1.7);
        }
    }
    if let Some(tp) = args.tp {
        let y = game.terrain.solid(tp[0], tp[1]).0 + 1.3;
        game.veh.teleport(Vec3::new(tp[0], y, tp[1]), tp[2]);
    }
    game.veh.awd = args.awd;
    if std::env::var("DIRT_JOB").map_or(false, |v| v == "fetch") {
        game.mission.stage = game::Stage::Fetch;
    }
    if args.trailer {
        game.trailer.park_behind(&game.veh, &game.terrain, 0.0);
        game.trailer.toggle(&game.veh);
    }
    if let Some(r) = args.rain {
        game.raining = r > 0.0;
        game.rain = r;
        game.overcast = if r > 0.0 { 1.0 } else { 0.0 };
        game.wetness = r;
    }
    if let Some(d) = args.dirt {
        game.veh.dirt = d[0];
        game.veh.mud_wet = d[1];
        for w in game.veh.wheels.iter_mut() {
            w.clog = d[0];
        }
    }
    game.veh.diff_lock = args.lock;
    if args.low {
        game.veh.mode = vehicle::DriveMode::Low;
    }
    if args.lights {
        game.veh.headlights = true;
    }
    for _ in 0..args.cam_mode {
        game.cam.next_mode();
    }
    if args.no_hud {
        game.show_hud = false;
    }
    if std::env::args().any(|a| a == "--crash-test") {
        // synthetic impacts for checking the damage model
        for (p, d, sev) in [(Vec3::new(3.4, 0.9, 0.5), Vec3::new(-1.0, 0.0, -0.2), 9.0), (Vec3::new(2.6, 0.9, -1.25), Vec3::new(0.2, 0.0, 1.0), 7.0), (Vec3::new(0.6, 2.35, -0.6), Vec3::new(0.0, -1.0, 0.2), 7.0), (Vec3::new(1.25, 1.9, 0.5), Vec3::new(-1.0, 0.0, 0.0), 4.0)] {
            let imp = vehicle::Impact { pole: false, point: p, dir: d, severity: sev };
            game.veh.apply_impact(&imp);
            game.scene.damage.deform(p, d, sev, false);
        }
    }
    if let Some(o) = args.orbit {
        let f = game.veh.forward();
        game.cam.set_orbit((-f.z).atan2(f.x) + o[0], o[1], o[2]);
    }
}

/// Off-screen mode: optionally drive a scripted input sequence, then save a screenshot.
fn headless(args: &Args) {
    let instance = make_instance();
    let (adapter, device, queue) = futures_lite::future::block_on(create_device(&instance, None, want_rt(args)));
    let quality = make_quality(args, None, (args.width, args.height));
    let world = world::World::generate();
    let terrain = terrain::Terrain::new(world);
    let mats = texgen::Materials::generate(quality.tex_res);
    let fmt = wgpu::TextureFormat::Rgba8Unorm;
    let (iw, ih) = quality.internal(args.width, args.height);
    let mut r = render::Renderer::new(device, queue, fmt, iw, ih, quality, &terrain, &mats);
    drop(mats);
    apply_render_args(&mut r, args, &adapter);
    let mut game = Game::new(&mut r, terrain, args.hour);
    game.show_help = false;
    apply_test_args(&mut game, args);
    let target = r.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shot"),
        size: wgpu::Extent3d { width: args.width, height: args.height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: fmt,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = target.create_view(&Default::default());
    let aspect = args.width as f32 / args.height as f32;
    let dt = 1.0 / 60.0;
    // script: "keys:seconds,keys:seconds" where keys are letters from wasd, space = '_', none = '-'
    let script = args.script.clone().unwrap_or_else(|| "-:1.0".into());
    let mut shots = 0;
    let mut auto_s = {
        // nearest point of the main road to the start position
        let road = &game.terrain.world.roads[0];
        let pos = glam::Vec2::new(game.veh.pos.x, game.veh.pos.z);
        let mut best = (1e9f32, 0.0f32);
        for (i, p) in road.path.pts.iter().enumerate() {
            let d = (*p - pos).length();
            if d < best.0 {
                best = (d, road.path.dist[i]);
            }
        }
        best.1
    };
    let auto_speed = args.auto_speed;
    for step in script.split(',') {
        let (keys, secs) = step.split_once(':').unwrap_or((step, "1"));
        let secs: f32 = secs.parse().unwrap_or(1.0);
        let n = (secs / dt) as usize;
        for k in 0..n {
            let mut inp = InputState { up: keys.contains('w'), down: keys.contains('s'), left: keys.contains('a'), right: keys.contains('d'), handbrake: keys.contains('_'), ..Default::default() };
            if keys.contains('P') {
                // autopilot: follow the main road with a simple pure-pursuit steering law
                let road = &game.terrain.world.roads[if keys.contains('2') { 1 } else { 0 }];
                let pos = glam::Vec2::new(game.veh.pos.x, game.veh.pos.z);
                let total = road.path.length();
                let mut best = (1e9f32, auto_s);
                let mut ds = -6.0;
                while ds < 14.0 {
                    let s = auto_s + ds;
                    let (p, _) = road.path.at(s);
                    let d = (p - pos).length();
                    if d < best.0 {
                        best = (d, s);
                    }
                    ds += 0.5;
                }
                auto_s = best.1;
                if road.path.closed {
                    auto_s = auto_s.rem_euclid(total);
                }
                let speed = game.veh.speed_fwd;
                let (tp, _) = road.path.at(auto_s + 5.5 + speed.abs() * 0.7);
                let f = game.veh.forward();
                let to = (tp - pos).normalize_or_zero();
                let cross = f.x * to.y - f.z * to.x; // > 0: target is to the right
                inp.left = cross < -0.05;
                inp.right = cross > 0.05;
                let target_speed = if cross.abs() > 0.3 { auto_speed * 0.6 } else { auto_speed };
                inp.up = speed < target_speed;
                inp.down = speed > target_speed + 2.5;
            }
            if k == 0 {
                inp.toggle_awd = keys.contains('g');
                inp.toggle_diff = keys.contains('f');
                inp.gear_down = keys.contains('q');
                inp.gear_up = keys.contains('e');
                inp.winch = keys.contains('x');
                inp.pause = keys.contains('p');
                inp.strap = keys.contains('u');
            }
            game.update(dt, &inp, aspect);
            if args.telemetry && k % 30 == 0 {
                println!("{}", game.telemetry());
            }
        }
        if keys.contains('!') {
            // intermediate screenshot
            if let Some(path) = &args.shot {
                settle(&mut game, &mut r, &view, args);
                render_headless(&mut game, &mut r, &view, args);
                let p = path.replace(".png", &format!("_{shots}.png"));
                save_texture(&r.device, &r.queue, &target, args.width, args.height, &p);
                shots += 1;
            }
        }
    }
    if args.telemetry {
        println!("{}", game.telemetry());
    }
    if args.bench > 0 {
        // warm up, then time whole frames (CPU work + waiting for the GPU to finish them)
        for _ in 0..10 {
            render_headless(&mut game, &mut r, &view, args);
        }
        r.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let (mut t_upd, mut t_cpu) = (0.0f64, 0.0f64);
        let t0 = std::time::Instant::now();
        for _ in 0..args.bench {
            let a = std::time::Instant::now();
            game.update(dt, &InputState { up: true, ..Default::default() }, aspect);
            let b = std::time::Instant::now();
            render_headless(&mut game, &mut r, &view, args);
            let c = std::time::Instant::now();
            r.device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            t_upd += (b - a).as_secs_f64();
            t_cpu += (c - b).as_secs_f64();
        }
        let total = t0.elapsed().as_secs_f64() / args.bench as f64 * 1000.0;
        let (iw, ih) = r.size();
        println!("bench {}x{} (internal {}x{}): {:.2} ms/frame = {:.1} fps | sim {:.2} ms, render-cpu {:.2} ms, gpu-wait {:.2} ms", args.width, args.height, iw, ih, total, 1000.0 / total, t_upd / args.bench as f64 * 1000.0, t_cpu / args.bench as f64 * 1000.0, total - (t_upd + t_cpu) / args.bench as f64 * 1000.0);
        if let Some(p) = r.prof.as_ref().filter(|p| p.on && p.samples > 0) {
            let sum: f32 = p.ms.iter().sum();
            let parts: Vec<String> = render::PROF_STAGES.iter().zip(p.ms.iter()).map(|(n, ms)| format!("{n} {ms:.2}")).collect();
            println!("gpu stages (ms, {} samples): {} | sum {:.2}", p.samples, parts.join(", "), sum);
        }
        if let Some(rt) = &r.rt {
            println!("ray tracing: mode {}, {} structures, {} triangles, {} instances", rt.mode, rt.stats.0, rt.stats.1, rt.instances);
        }
    }
    settle(&mut game, &mut r, &view, args);
    for _ in 0..3 {
        render_headless(&mut game, &mut r, &view, args);
    }
    save_texture(&r.device, &r.queue, &target, args.width, args.height, args.shot.as_ref().unwrap());
}

/// A still taken with ray tracing needs a few frames for the accumulated light to settle.
fn settle(game: &mut Game, r: &mut render::Renderer, view: &wgpu::TextureView, args: &Args) {
    if r.rt_active() {
        for _ in 0..40 {
            render_headless(game, r, view, args);
        }
    }
}

fn render_headless(game: &mut Game, r: &mut render::Renderer, view: &wgpu::TextureView, args: &Args) {
    if let Some(c) = args.cam {
        let (yaw, pitch) = (c[3], c[4]);
        let dir = Vec3::new(yaw.cos() * pitch.cos(), pitch.sin(), -yaw.sin() * pitch.cos());
        game.camera = render::Camera { pos: Vec3::new(c[0], c[1], c[2]), dir, up: Vec3::Y, fov_y: 55f32.to_radians(), near: 0.15, aspect: 1.0 };
    }
    game.render(r, view);
}

pub fn save_texture(device: &wgpu::Device, queue: &wgpu::Queue, tex: &wgpu::Texture, w: u32, h: u32, path: &str) {
    let bpr = (w * 4).div_ceil(256) * 256;
    let buf = device.create_buffer(&wgpu::BufferDescriptor { label: Some("readback"), size: (bpr * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut enc = device.create_command_encoder(&Default::default());
    enc.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo { buffer: &buf, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bpr), rows_per_image: Some(h) } },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit(Some(enc.finish()));
    let slice = buf.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = slice.get_mapped_range().expect("screenshot buffer not mapped");
    let mut img = image::RgbaImage::new(w, h);
    for y in 0..h {
        let row = &data[(y * bpr) as usize..(y * bpr + w * 4) as usize];
        img.as_flat_samples_mut().samples[(y * w * 4) as usize..((y + 1) * w * 4) as usize].copy_from_slice(row);
    }
    for p in img.pixels_mut() {
        p.0[3] = 255;
    }
    img.save(path).expect("failed to save screenshot");
    eprintln!("saved {path}");
}

// ------------------------------------------------------------------------------------------------ windowed
struct State {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    renderer: render::Renderer,
    game: Game,
    input: InputState,
    last: std::time::Instant,
    audio: audio::Audio,
    grabbed: bool,
    fps_log: bool,
    fps_acc: (f32, u32),
}

struct App {
    args: Args,
    state: Option<State>,
}

impl State {
    fn new(el: &ActiveEventLoop, args: &Args) -> State {
        let mut attrs = Window::default_attributes().with_title("DIRT RUNNER").with_inner_size(winit::dpi::PhysicalSize::new(args.width, args.height));
        if !args.windowed {
            attrs = attrs.with_fullscreen(Some(Fullscreen::Borderless(None)));
        }
        let window = Arc::new(el.create_window(attrs).expect("failed to create window"));
        let instance = make_instance();
        let surface = instance.create_surface(window.clone()).expect("failed to create surface");
        let (adapter, device, queue) = futures_lite::future::block_on(create_device(&instance, Some(&surface), want_rt(args)));
        let caps = surface.get_capabilities(&adapter);
        let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(caps.formats[0]);
        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: if args.vsync { wgpu::PresentMode::AutoVsync } else { wgpu::PresentMode::AutoNoVsync },
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: wgpu::SurfaceColorSpace::Auto,
        };
        surface.configure(&device, &config);
        let discrete = adapter.get_info().device_type == wgpu::DeviceType::DiscreteGpu;
        let budget = if cfg!(target_os = "macos") {
            // every Mac is a laptop-class GPU as far as this game goes; the Intel ones are slower still
            if cfg!(target_arch = "x86_64") {
                Some(if discrete { 2.0e6 } else { 1.0e6 })
            } else {
                Some(3.0e6)
            }
        } else if discrete {
            None
        } else {
            Some(3.0e6)
        };
        let quality = make_quality(args, budget, (config.width, config.height));
        eprintln!("quality: shadows {}px, terrain grid {}, render scale {:.0}%", quality.shadow_res, quality.clip_n, quality.render_scale * 100.0);
        let world = world::World::generate();
        let terrain = terrain::Terrain::new(world);
        let mats = texgen::Materials::generate(quality.tex_res);
        let (iw, ih) = quality.internal(config.width, config.height);
        let mut renderer = render::Renderer::new(device, queue, format, iw, ih, quality, &terrain, &mats);
        drop(mats);
        apply_render_args(&mut renderer, args, &adapter);
        let mut game = Game::new(&mut renderer, terrain, args.hour);
        apply_test_args(&mut game, args);
        if renderer.rt_active() {
            game.say("RAY-TRACED REFLECTIONS ON  -  K TO SWITCH");
        }
        let audio = audio::Audio::new(!args.mute);
        State { window, surface, config, renderer, game, input: InputState::default(), last: std::time::Instant::now(), audio, grabbed: false, fps_log: std::env::args().any(|a| a == "--fps-log"), fps_acc: (0.0, 0) }
    }

    fn grab(&mut self, on: bool) {
        if on {
            let ok = self.window.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| self.window.set_cursor_grab(CursorGrabMode::Confined)).is_ok();
            self.window.set_cursor_visible(!ok);
            self.grabbed = ok;
        } else {
            let _ = self.window.set_cursor_grab(CursorGrabMode::None);
            self.window.set_cursor_visible(true);
            self.grabbed = false;
        }
    }

    fn key(&mut self, code: KeyCode, down: bool, repeat: bool) {
        let i = &mut self.input;
        let edge = down && !repeat;
        match code {
            KeyCode::KeyW | KeyCode::ArrowUp => {
                i.up = down;
                i.menu_up |= edge;
            }
            KeyCode::KeyS | KeyCode::ArrowDown => {
                i.down = down;
                i.menu_down |= edge;
            }
            KeyCode::KeyA | KeyCode::ArrowLeft => i.left = down,
            KeyCode::KeyD | KeyCode::ArrowRight => i.right = down,
            KeyCode::Space => {
                i.handbrake = down;
                i.menu_select |= edge;
            }
            KeyCode::Enter | KeyCode::NumpadEnter => i.menu_select |= edge,
            KeyCode::KeyF => i.toggle_diff |= edge,
            KeyCode::KeyG => i.toggle_awd |= edge,
            KeyCode::KeyQ => i.gear_down |= edge,
            KeyCode::KeyE => i.gear_up |= edge,
            KeyCode::KeyC => i.next_cam |= edge,
            KeyCode::KeyR => i.reset |= edge,
            KeyCode::Backspace => i.respawn |= edge,
            KeyCode::Escape => i.pause |= edge,
            KeyCode::KeyL => i.lights |= edge,
            KeyCode::KeyT => i.time_fwd |= edge,
            KeyCode::KeyY => i.time_back |= edge,
            KeyCode::KeyH => i.help |= edge,
            KeyCode::KeyX => i.winch |= edge,
            KeyCode::KeyB => i.repair |= edge,
            KeyCode::KeyU => i.strap |= edge,
            KeyCode::KeyN => i.weather |= edge,
            KeyCode::KeyJ => i.hitch |= edge,
            KeyCode::KeyV => i.swap_vehicle |= edge,
            KeyCode::F1 => i.hud_toggle |= edge,
            KeyCode::KeyK if edge => {
                // ray tracing: off -> reflections -> + shadows and bounce light (low) -> the same, every pixel (high)
                let msg = match &mut self.renderer.rt {
                    Some(rt) => {
                        let step = if !rt.mirrors { 1 } else { rt.mode + 2 } % 4;
                        rt.mirrors = step > 0;
                        rt.mode = step.saturating_sub(1);
                        ["RAY TRACING OFF", "RAY TRACING: REFLECTIONS", "RAY TRACING: REFLECTIONS + SHADOWS (LOW)", "RAY TRACING: REFLECTIONS + SHADOWS (HIGH)"][step as usize]
                    }
                    None => "RAY TRACING NOT SUPPORTED ON THIS GPU",
                };
                self.game.say(msg);
            }
            KeyCode::F2 if edge => {
                let n = render::DEBUG_VIEWS.len() as u32;
                self.renderer.debug_view = (self.renderer.debug_view + 1) % n;
                self.game.say(&format!("VIEW: {}", render::DEBUG_VIEWS[self.renderer.debug_view as usize].to_uppercase()));
            }
            KeyCode::F3 if edge => {
                if let Some(p) = &mut self.renderer.prof {
                    p.on = !p.on;
                    p.samples = 0;
                }
                self.game.show_prof = !self.game.show_prof;
            }
            KeyCode::F11 if edge => {
                let fs = self.window.fullscreen().is_some();
                self.window.set_fullscreen(if fs { None } else { Some(Fullscreen::Borderless(None)) });
            }
            _ => {}
        }
    }

    fn frame(&mut self, el: &ActiveEventLoop) {
        let now = std::time::Instant::now();
        let dt = (now - self.last).as_secs_f32();
        self.last = now;
        if self.fps_log {
            self.fps_acc.0 += dt;
            self.fps_acc.1 += 1;
            if self.fps_acc.0 >= 1.0 {
                eprintln!("fps {:.1} ({}x{})", self.fps_acc.1 as f32 / self.fps_acc.0, self.config.width, self.config.height);
                self.fps_acc = (0.0, 0);
            }
        }
        let aspect = self.config.width as f32 / self.config.height as f32;
        let was_paused = self.game.paused;
        self.game.update(dt, &self.input, aspect);
        if self.game.paused != was_paused {
            let g = !self.game.paused;
            self.grab(g);
        }
        if self.game.quit {
            el.exit();
            return;
        }
        if (self.game.render_scale - self.renderer.quality.render_scale).abs() > 0.001 {
            self.renderer.quality.render_scale = self.game.render_scale;
            let (iw, ih) = self.renderer.quality.internal(self.config.width, self.config.height);
            self.renderer.resize(iw, ih);
        }
        self.audio.set(self.game.audio);
        // clear one-shot inputs
        let keep = self.input;
        self.input = InputState { up: keep.up, down: keep.down, left: keep.left, right: keep.right, handbrake: keep.handbrake, ..Default::default() };
        use wgpu::CurrentSurfaceTexture as T;
        match self.surface.get_current_texture() {
            T::Success(frame) | T::Suboptimal(frame) => {
                let view = frame.texture.create_view(&Default::default());
                self.game.render(&mut self.renderer, &view);
                self.renderer.queue.present(frame);
            }
            T::Outdated | T::Lost => {
                self.surface.configure(&self.renderer.device, &self.config);
            }
            // window hidden or minimised: nothing to draw, do not spin the CPU
            _ => std::thread::sleep(std::time::Duration::from_millis(16)),
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.state.is_none() {
            let mut st = State::new(el, &self.args);
            st.grab(true);
            st.last = std::time::Instant::now();
            self.state = Some(st);
        }
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(st) = self.state.as_mut() else { return };
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Resized(size) => {
                if size.width > 0 && size.height > 0 {
                    st.config.width = size.width;
                    st.config.height = size.height;
                    st.surface.configure(&st.renderer.device, &st.config);
                    let (iw, ih) = st.renderer.quality.internal(size.width, size.height);
                    st.renderer.resize(iw, ih);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    st.key(code, event.state == ElementState::Pressed, event.repeat);
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                st.input.scroll += match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 60.0,
                };
            }
            WindowEvent::MouseInput { state: ElementState::Pressed, .. } => {
                if !st.grabbed && !st.game.paused {
                    st.grab(true);
                }
            }
            WindowEvent::Focused(false) => {
                st.grab(false);
                st.input = InputState::default();
            }
            WindowEvent::RedrawRequested => st.frame(el),
            _ => {}
        }
    }
    fn device_event(&mut self, _el: &ActiveEventLoop, _id: winit::event::DeviceId, event: DeviceEvent) {
        if let (Some(st), DeviceEvent::MouseMotion { delta }) = (self.state.as_mut(), event) {
            if st.grabbed {
                st.input.mouse_dx += delta.0 as f32;
                st.input.mouse_dy += delta.1 as f32;
            }
        }
    }
    fn about_to_wait(&mut self, _el: &ActiveEventLoop) {
        if let Some(st) = &self.state {
            st.window.request_redraw();
        }
    }
}

fn dump_textures(dir: &str) {
    let mats = texgen::Materials::generate(512);
    for l in 0..mats.layers {
        let a = &mats.albedo[l][0];
        let mut img = image::RgbaImage::new(512, 512);
        for (i, p) in img.pixels_mut().enumerate() {
            let al = a[i * 4 + 3] as f32 / 255.0;
            let cutout = matches!(l as u8, 9..=13 | 26 | 28 | 29);
            let k = if cutout { al } else { 1.0 };
            let bg = [200.0, 60.0, 200.0];
            for c in 0..3 {
                p.0[c] = (a[i * 4 + c] as f32 * k + bg[c] * (1.0 - k)) as u8;
            }
            p.0[3] = 255;
        }
        img.save(format!("{dir}/tex_{l:02}.png")).unwrap();
    }
}

fn main() {
    let args = parse_args();
    if let Some(i) = std::env::args().position(|a| a == "--audio-dump") {
        // write a few seconds of the idle-in-the-village mix as raw f32 samples
        let mut p = audio::AudioParams { rpm: 560.0, cluck: 0.5, village: 1.0, ..Default::default() };
        // optional: "--hit K" strikes one impact sound of that kind at the start
        if let Some(j) = std::env::args().position(|a| a == "--hit") {
            p.hit(std::env::args().nth(j + 1).and_then(|v| v.parse().ok()).unwrap_or(0), 0.9);
        }
        let data = audio::render_offline(p, if p.hit_seq > 0 { 2.0 } else { 20.0 }, 44100.0);
        let peak = data.iter().fold(0.0f32, |a, b| a.max(b.abs()));
        eprintln!("audio: {} samples, peak {:.3}, finite {}", data.len(), peak, data.iter().all(|v| v.is_finite()));
        std::fs::write(std::env::args().nth(i + 1).unwrap(), bytemuck::cast_slice(&data)).unwrap();
        return;
    }
    if let Some(i) = std::env::args().position(|a| a == "--dump-tex") {
        dump_textures(&std::env::args().nth(i + 1).unwrap());
        return;
    }
    if let Some(i) = std::env::args().position(|a| a == "--dump-maps") {
        // the world's splat and detail maps as images, for tuning the ground
        let dir = std::env::args().nth(i + 1).unwrap();
        let w = world::World::generate();
        let n = world::SM as u32;
        for (name, data, chans) in [("splat", &w.splat, [0usize, 1, 2]), ("detail", &w.detail, [0, 1, 2]), ("detail_moss", &w.detail, [3, 3, 3])] {
            let mut img = image::RgbaImage::new(n, n);
            for (k, p) in img.pixels_mut().enumerate() {
                p.0 = [data[k][chans[0]], data[k][chans[1]], data[k][chans[2]], 255];
            }
            img.save(format!("{dir}/map_{name}.png")).unwrap();
        }
        return;
    }
    if std::env::args().any(|a| a == "--list-props") {
        // where things are, for aiming test drives
        let w = world::World::generate();
        for p in &w.props {
            println!("{:?} {:.1} {:.1} {:.1} yaw={:.2} sc={:.2}", p.kind, p.pos.x, p.pos.y, p.pos.z, p.yaw, p.scale.x);
        }
        for c in w.cyls.iter().filter(|c| c.tree != u32::MAX && c.r > 0.0 && c.r < 0.18) {
            println!("thin-tree {:.1} {:.1} r={:.2}", c.x, c.z, c.r);
        }
        for l in &w.loose {
            println!("loose:{:?} {:.1} {:.1} {:.1}", l.kind, l.pos.x, l.pos.y, l.pos.z);
        }
        return;
    }
    if args.shot.is_some() {
        headless(&args);
        return;
    }
    let el = EventLoop::new().expect("failed to create event loop");
    el.set_control_flow(ControlFlow::Poll);
    let mut app = App { args, state: None };
    el.run_app(&mut app).expect("event loop error");
}

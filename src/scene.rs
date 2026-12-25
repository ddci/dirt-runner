//! Scene: model registry, static instances (trees, props), culling and draw-list building.
use crate::mesh::Vertex;
use crate::render::*;
use crate::util::Rng;
use crate::world::*;
use glam::{Mat4, Quat, Vec3};

pub struct StaticInst {
    pub center: Vec3,
    pub radius: f32,
    pub models: [u32; 3],
    pub inst: Instance,
    pub lod_dist: [f32; 2],
    pub max_dist: f32,
    pub shadow_dist: f32,
}

pub struct VehicleModels {
    /// the van: its body, and the steering wheel it shares with the truck
    pub van_body: usize,
    /// the Mazda, when its model file is there
    pub ez60: Option<crate::ez60::Ez60Models>,
    pub body: usize,
    pub wheel: usize,
    pub axle_f: usize,
    pub axle_r: usize,
    pub shaft: usize,
    pub shock: usize,
    pub spring: usize,
    pub steering: usize,
    pub needle: usize,
}

/// CPU copy of the truck body mesh for crash deformation.
pub struct BodyDamage {
    pristine: Vec<Vertex>,
    verts: Vec<Vertex>,
    disp: Vec<Vec3>,
    idx: Vec<u32>,
    glass_start: usize,
    /// crack level per glass pane (index = pane id)
    pub crack: [f32; 8],
    dirty: bool,
}

/// Outcome of a deformation: panes that shattered (centre in chassis coordinates).
pub struct DamageResult {
    pub shattered: Vec<Vec3>,
}

impl BodyDamage {
    /// Dent the body around `point` (chassis coordinates) along `dir`.
    pub fn deform(&mut self, point: Vec3, dir: Vec3, severity: f32, pole: bool) -> DamageResult {
        // a tree trunk leaves a deep, narrow crease; a flat obstacle a broad dent
        let depth = (severity * if pole { 0.065 } else { 0.045 }).clamp(0.03, 0.5);
        let radius = if pole { 0.42 + depth * 1.3 } else { 0.55 + depth * 2.2 };
        let dir = dir.normalize_or_zero();
        let mut touched = vec![false; self.verts.len()];
        let mut pane_hit = [false; 8];
        for i in 0..self.verts.len() {
            let p0 = Vec3::from(self.pristine[i].pos);
            let d = (p0 - point).length();
            if d >= radius {
                continue;
            }
            let w = (1.0 - d / radius).powi(2);
            // crumple: position-keyed jitter so duplicated vertices stay welded
            let q = (p0 * 23.0).round();
            let h = crate::util::hash3i(q.x as i32, q.y as i32, q.z as i32, 17);
            let j = Vec3::new(crate::util::h01(h) - 0.5, crate::util::h01(h.rotate_left(9)) - 0.5, crate::util::h01(h.rotate_left(18)) - 0.5);
            let mut disp = self.disp[i] + dir * depth * w * (1.0 + j.x * 0.6) + j * depth * w * 0.45;
            let l = disp.length();
            if l > 0.6 {
                disp *= 0.6 / l;
            }
            self.disp[i] = disp;
            self.verts[i].pos = (p0 + disp).into();
            touched[i] = true;
            if i >= self.glass_start && d < radius * 0.9 {
                pane_hit[(self.verts[i].params[3] as usize).min(7)] = true;
            }
        }
        // rebuild normals of the dented area from its faces
        let mut acc = vec![Vec3::ZERO; self.verts.len()];
        for t in self.idx.chunks_exact(3) {
            let (a, b, c) = (t[0] as usize, t[1] as usize, t[2] as usize);
            if !(touched[a] || touched[b] || touched[c]) {
                continue;
            }
            let (pa, pb, pc) = (Vec3::from(self.verts[a].pos), Vec3::from(self.verts[b].pos), Vec3::from(self.verts[c].pos));
            let n = (pb - pa).cross(pc - pa);
            for v in [a, b, c] {
                if touched[v] {
                    acc[v] += n;
                }
            }
        }
        for i in 0..self.verts.len() {
            if touched[i] && acc[i].length_squared() > 1e-12 {
                let old = Vec3::from(self.verts[i].nrm);
                let n = acc[i].normalize();
                self.verts[i].nrm = old.lerp(n, 0.85).normalize_or(n).into();
            }
        }
        // glass: crack, then shatter
        let mut shattered = Vec::new();
        for pane in 1..8 {
            if !pane_hit[pane] || self.crack[pane] >= 1.0 || severity < 2.0 {
                continue;
            }
            self.crack[pane] = (self.crack[pane] + (severity - 1.5) * 0.3).min(1.0);
            let gone = self.crack[pane] >= 1.0;
            let mut centre = Vec3::ZERO;
            let mut n = 0.0;
            for i in self.glass_start..self.verts.len() {
                if self.verts[i].params[3] as usize == pane {
                    centre += Vec3::from(self.verts[i].pos);
                    n += 1.0;
                }
            }
            centre /= f32::max(n, 1.0);
            for i in self.glass_start..self.verts.len() {
                if self.verts[i].params[3] as usize == pane {
                    self.verts[i].color[3] = ((1.0 - self.crack[pane]) * 255.0) as u8;
                    if gone {
                        self.verts[i].pos = centre.into();
                    }
                }
            }
            if gone {
                shattered.push(centre);
            }
        }
        self.dirty = true;
        DamageResult { shattered }
    }
    pub fn repair(&mut self) {
        self.verts.copy_from_slice(&self.pristine);
        for d in &mut self.disp {
            *d = Vec3::ZERO;
        }
        self.crack = [0.0; 8];
        self.dirty = true;
    }
}

struct Falling {
    tree: usize,
    axis: Vec3,
    dir: Vec3,
    /// trunk radius, and the angle at which the trunk comes to rest on the ground
    r: f32,
    rest: f32,
    t: f32,
}

pub struct Scene {
    pub statics: Vec<StaticInst>,
    pub veh: VehicleModels,
    pub cable: usize,
    /// static-instance index of each world prop
    pub prop_static: Vec<usize>,
    pub damage: BodyDamage,
    pub npc_models: crate::npc::NpcModels,
    pub wild_models: crate::wildlife::WildModels,
    pub debris_models: crate::debris::DebrisModels,
    falling: Vec<Falling>,
    /// models that are light, not matter: never traced
    pub rt_skip: Vec<usize>,
    /// rooms with a lamp on after dark: position and colour
    pub window_lights: Vec<(Vec3, [f32; 3])>,
    n_models: usize,
    buckets: Vec<Vec<Vec<Instance>>>,
}

/// One dynamic object for this frame.
pub struct Dyn {
    pub model: usize,
    pub inst: Instance,
    pub center: Vec3,
    pub radius: f32,
}

impl Scene {
    pub fn new(r: &mut Renderer, world: &World) -> Scene {
        let t0 = std::time::Instant::now();
        let mut statics = Vec::new();
        // ---- trees
        let tree_descs = crate::trees::build_all();
        let mut tree_ids: Vec<Vec<[u32; 3]>> = Vec::new();
        let mut tree_bounds: Vec<Vec<(Vec3, f32)>> = Vec::new();
        for sp in &tree_descs {
            let mut v_ids = Vec::new();
            let mut v_b = Vec::new();
            for var in sp {
                let ids = [r.add_model(&var[0]) as u32, r.add_model(&var[1]) as u32, r.add_model(&var[2]) as u32];
                v_b.push(r.model_bounds(ids[0] as usize));
                v_ids.push(ids);
            }
            tree_ids.push(v_ids);
            tree_bounds.push(v_b);
        }
        let q = r.quality.tree_lod * std::env::var("DIRT_LODK").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
        // undergrowth is scanned: four shrubs of real leaves stand in for the drawn bushes
        let shrub_ids: Vec<[u32; 3]> = (1..=4)
            .map(|k| {
                let l = crate::scan::load(&format!("shrub_{k}"));
                [r.add_model(&l[0]) as u32, r.add_model(&l[1]) as u32, r.add_model(&l[2]) as u32]
            })
            .collect();
        let shrub_bounds: Vec<(Vec3, f32)> = shrub_ids.iter().map(|i| r.model_bounds(i[0] as usize)).collect();
        for t in &world.trees {
            let si = t.species as usize;
            let vi = t.variant as usize % 3;
            let (mut bc, mut br) = tree_bounds[si][vi];
            let mut models = tree_ids[si][vi];
            let mut scale = t.scale;
            if t.species == Species::Bush {
                let k = (((t.pos.x * 12.9898 + t.pos.z * 78.233).sin() * 43758.547).fract().abs() * 4.0) as usize % 4;
                models = shrub_ids[k];
                (bc, br) = shrub_bounds[k];
                scale *= 1.55;
            }
            let m = Mat4::from_scale_rotation_translation(Vec3::splat(scale), Quat::from_rotation_y(t.yaw), t.pos);
            let small = matches!(t.species, Species::Sapling | Species::Bush | Species::Rowan);
            statics.push(StaticInst {
                center: m.transform_point3(bc),
                radius: br * scale,
                models,
                inst: Instance::new(m, [t.tint[0], t.tint[1], t.tint[2], (t.pos.x * 0.37 + t.pos.z * 0.71).fract().abs()]),
                lod_dist: if small { [16.0 * q, 42.0 * q] } else { [25.0 * q, 72.0 * q] },
                max_dist: if small { 130.0 * q } else { 1e9 },
                shadow_dist: if small { 45.0 } else { 1e9 },
            });
        }
        // ---- props
        use crate::props;
        // where each model's lit rooms are (for the far-off sparks of windows)
        let rooms_of = std::cell::RefCell::new(std::collections::HashMap::<u32, Vec<Vec3>>::new());
        let mut window_lights: Vec<(Vec3, [f32; 3])> = Vec::new();
        let add = |r: &mut Renderer, mut d: ModelDesc| -> u32 {
            let rooms = crate::glow::rooms(&d.opaque);
            // window panes go to the glass pass, so that the rooms behind them show through
            let mut glass = crate::mesh::Mesh::default();
            let mut keep = Vec::with_capacity(d.opaque.idx.len());
            let mut map = std::collections::HashMap::new();
            for t in d.opaque.idx.chunks(3) {
                if d.opaque.verts[t[0] as usize].params[1] == crate::mesh::M_GLASS {
                    for i in t {
                        let ni = *map.entry(*i).or_insert_with(|| {
                            glass.verts.push(d.opaque.verts[*i as usize]);
                            glass.verts.len() as u32 - 1
                        });
                        glass.idx.push(ni);
                    }
                } else {
                    keep.extend_from_slice(t);
                }
            }
            let id = if glass.idx.is_empty() {
                r.add_model(&d) as u32
            } else {
                d.opaque.idx = keep;
                r.add_model_ex(&d, &glass).0 as u32
            };
            if !rooms.is_empty() {
                rooms_of.borrow_mut().insert(id, rooms);
            }
            id
        };
        let houses: Vec<u32> = (0..4).map(|v| add(r, props::house(v))).collect();
        let sheds: Vec<u32> = (0..3).map(|v| add(r, props::shed(v))).collect();
        let banya = add(r, props::banya());
        let well = add(r, props::well());
        let fences: Vec<u32> = (0..3).map(|v| add(r, props::fence(v))).collect();
        let piles: Vec<u32> = (0..2).map(|v| add(r, props::wood_pile(v))).collect();
        let pole = add(r, props::pole());
        let log = add(r, props::lying_log());
        let stumps: Vec<u32> = (0..2).map(|v| add(r, props::stump(v))).collect();
        let rocks: Vec<u32> = (0..3).map(|v| add(r, props::rock(v))).collect();
        let bridge = add(r, props::bridge());
        let hay: Vec<u32> = (0..2).map(|v| add(r, props::hay_stack(v))).collect();
        let barrels: Vec<u32> = (0..2).map(|v| add(r, props::barrel(v))).collect();
        let sign = add(r, props::sign());
        use crate::props2;
        let twigs: Vec<u32> = (0..3).map(|v| add(r, props2::twig(v))).collect();
        let stones: Vec<u32> = (0..3).map(|v| add(r, props2::stones(v))).collect();
        let panels: Vec<u32> = (0..3).map(|v| add(r, props2::fence_panel(v))).collect();
        let tower = add(r, props2::water_tower());
        let garage = add(r, props2::garage());
        let slabs: Vec<u32> = (0..2).map(|v| add(r, props2::slab_stack(v))).collect();
        let road_slab = add(r, props2::road_slab());
        let cistern = add(r, props2::cistern());
        let gate = add(r, props2::gate_leaf());
        let bus = add(r, props2::bus_stop());
        let lamp = add(r, props2::lamp_post());
        let laundry = add(r, props2::laundry());
        let chapel = add(r, props::chapel());
        let beds: Vec<u32> = (0..3).map(|v| add(r, props2::garden_bed(v))).collect();
        let greenhouse = add(r, props2::greenhouse());
        let walls: Vec<u32> = (0..3).map(|v| add(r, props2::dry_wall(v))).collect();
        // ---- the town's buildings and street furniture (`PropKind::Town`), up to three levels of detail each
        let town_ids: Vec<([u32; 3], [f32; 2], f32)> = (0..crate::town::T_COUNT as u8)
            .map(|k| {
                let (lods, dist, max_dist) = crate::town_bld::model(k);
                let ids: Vec<u32> = lods.into_iter().map(|d| add(r, d)).collect();
                ([ids[0], ids[1.min(ids.len() - 1)], ids[2.min(ids.len() - 1)]], dist, max_dist)
            })
            .collect();
        // ---- scanned stones and dead wood, each in three levels of detail
        let scan3 = |r: &mut Renderer, name: &str| -> [u32; 3] {
            let l = crate::scan::load(name);
            [r.add_model(&l[0]) as u32, r.add_model(&l[1]) as u32, r.add_model(&l[2]) as u32]
        };
        let s_rocks: Vec<[u32; 3]> = (1..=16).map(|k| scan3(r, &format!("rock_{k}"))).collect();
        let s_stumps: Vec<[u32; 3]> = (1..=2).map(|k| scan3(r, &format!("stump_{k}"))).collect();
        let s_logs: Vec<[u32; 3]> = (1..=2).map(|k| scan3(r, &format!("log_{k}"))).collect();
        let s_branches: Vec<[u32; 3]> = (1..=3).map(|k| scan3(r, &format!("branch_{k}"))).collect();
        let s_roots: Vec<[u32; 3]> = (1..=2).map(|k| scan3(r, &format!("roots_{k}"))).collect();
        let s_ferns: Vec<[u32; 3]> = (1..=4).map(|k| scan3(r, &format!("fern_{k}"))).collect();
        // a handful of small stones lying together, made of the same scans
        let s_stones: Vec<[u32; 3]> = (0..4u64)
            .map(|v| {
                let mut rng = Rng::new(4100 + v * 13);
                let mut lods = [0u32; 3];
                let picks: Vec<(usize, Mat4)> = (0..5 + rng.int(4) as usize)
                    .map(|_| {
                        let sc = rng.range(0.035, 0.11) * if rng.chance(0.2) { 1.8 } else { 1.0 };
                        let pos = Vec3::new(rng.sf() * 0.55, sc * rng.range(0.1, 0.45), rng.sf() * 0.55);
                        (rng.int(13) as usize + 1, Mat4::from_scale_rotation_translation(Vec3::new(sc * rng.range(0.9, 1.4), sc * rng.range(0.6, 1.0), sc), Quat::from_rotation_y(rng.range(0.0, 6.28)), pos))
                    })
                    .collect();
                for (li, id) in lods.iter_mut().enumerate() {
                    let mut b = crate::mesh::MeshBuilder::new();
                    for (k, m) in &picks {
                        // small things: one level coarser than the boulder they were scanned as
                        let src = crate::scan::load(&format!("rock_{k}"));
                        b.append(&src[(li + 1).min(2)].opaque, *m);
                    }
                    *id = r.add_model(&ModelDesc { opaque: b.finish(), cutout: crate::mesh::Mesh::default() }) as u32;
                }
                lods
            })
            .collect();
        let pick = |p: Vec3, n: usize| -> usize { (((p.x * 12.9898 + p.z * 78.233).sin() * 43758.547).fract().abs() * n as f32) as usize % n };
        // everything in the junk table, in its order
        let s_junk: Vec<[u32; 3]> = JUNK.iter().map(|j| scan3(r, j.0)).collect();
        // nothing put up by hand stands quite straight: each pole and lamp leans its own way
        let lean = |p: Vec3, amount: f32| -> Quat {
            let a = (p.x * 3.7 + p.z * 1.3).sin() * 43758.547;
            let b = (p.x * 1.1 - p.z * 5.9).sin() * 24634.633;
            Quat::from_rotation_x((a.fract() - 0.5) * amount) * Quat::from_rotation_z((b.fract() - 0.5) * amount)
        };
        let pole_half = crate::scan::half("pole_1");
        let mut prop_static = Vec::new();
        for p in &world.props {
            prop_static.push(statics.len());
            let v = p.variant as usize;
            if p.kind == PropKind::Town {
                let (models, lod_dist, max_dist) = town_ids[v];
                // signs, frames and posts lean; walls do not
                let tilt = if crate::town::leans(p.variant) { lean(p.pos, 0.07) } else { Quat::IDENTITY };
                let m = Mat4::from_rotation_translation(tilt * Quat::from_rotation_y(p.yaw), p.pos);
                let (bc, br) = r.model_bounds(models[0] as usize);
                let q = r.quality.tree_lod;
                // no two buildings have weathered alike
                let k = 0.9 + 0.2 * (((p.pos.x * 7.13 + p.pos.z * 3.71).sin() * 43758.5).fract().abs());
                let w = ((p.pos.x * 1.7 - p.pos.z * 9.1).sin() * 24634.6).fract().abs();
                if let Some(rs) = rooms_of.borrow().get(&models[0]) {
                    crate::glow::lit(rs, m, &mut window_lights);
                }
                statics.push(StaticInst { center: m.transform_point3(bc), radius: br, models, inst: Instance::new(m, [k * (0.97 + 0.07 * w), k, k * (1.03 - 0.08 * w), 0.0]), lod_dist: [lod_dist[0] * q, lod_dist[1] * q], max_dist, shadow_dist: if br < 1.0 { 60.0 } else { 1e9 } });
                continue;
            }
            let scanned: Option<([u32; 3], f32, [f32; 2])> = match p.kind {
                PropKind::Rock => Some((s_rocks[pick(p.pos, 16)], 320.0, [14.0 + 9.0 * p.scale.max_element(), 45.0 + 30.0 * p.scale.max_element()])),
                PropKind::Stump => Some((s_stumps[pick(p.pos, 2)], 200.0, [24.0, 70.0])),
                PropKind::Log => Some((s_logs[pick(p.pos, 2)], 260.0, [26.0, 80.0])),
                PropKind::Twig => Some((s_branches[pick(p.pos, 3)], 90.0, [12.0, 35.0])),
                PropKind::Stones => Some((s_stones[pick(p.pos, 4)], 70.0, [9.0, 26.0])),
                _ => None,
            };
            let scanned = match p.kind {
                PropKind::Junk => {
                    let big = crate::scan::half(JUNK[v].0).max_element() * p.scale.x;
                    Some((s_junk[v], if big > 1.0 { 420.0 } else { 60.0 + 110.0 * big }, [7.0 + 16.0 * big, 22.0 + 50.0 * big]))
                }
                PropKind::Pole => Some((s_junk[pick(p.pos, 3)], 500.0, [26.0, 80.0])),
                _ => scanned,
            };
            if let Some((models, max_dist, lod_dist)) = scanned {
                let m = match p.kind {
                    // junk: `scale` = (size, pose, lean); the position is its middle
                    PropKind::Junk => Mat4::from_translation(p.pos) * Mat4::from_quat(Quat::from_rotation_y(p.yaw) * lean(p.pos, p.scale.z * 2.0) * junk_pose(p.scale.y)) * Mat4::from_scale(Vec3::splat(p.scale.x)),
                    // the old drawn pole stood on its foot and was a little taller than the scanned one
                    PropKind::Pole => Mat4::from_translation(p.pos - Vec3::Y * 0.25) * Mat4::from_quat(Quat::from_rotation_y(p.yaw + std::f32::consts::FRAC_PI_2) * lean(p.pos, 0.09)) * Mat4::from_translation(Vec3::Y * pole_half.y * 1.15) * Mat4::from_scale(Vec3::splat(1.15)),
                    _ => Mat4::from_scale_rotation_translation(p.scale, Quat::from_rotation_y(p.yaw), p.pos),
                };
                let (bc, br) = r.model_bounds(models[0] as usize);
                let smax = p.scale.max_element();
                let q = r.quality.tree_lod;
                statics.push(StaticInst { center: m.transform_point3(bc), radius: br * smax, models, inst: Instance::new(m, [1.0, 1.0, 1.0, 0.0]), lod_dist: [lod_dist[0] * q, lod_dist[1] * q], max_dist, shadow_dist: if br * smax < 1.0 { 60.0 } else { 1e9 } });
                continue;
            }
            let (id, max_dist) = match p.kind {
                PropKind::House => (houses[v % 4], 1e9),
                PropKind::Shed => (sheds[v % 3], 1e9),
                PropKind::Banya => (banya, 1e9),
                PropKind::Well => (well, 400.0),
                PropKind::Fence => (fences[v % 3], 260.0),
                PropKind::WoodPile => (piles[v % 2], 300.0),
                PropKind::Pole | PropKind::Junk | PropKind::Town => (pole, 500.0),
                PropKind::Log => (log, 220.0),
                PropKind::Stump => (stumps[v % 2], 160.0),
                PropKind::Rock => (rocks[v % 3], 260.0),
                PropKind::Bridge => (bridge, 1e9),
                PropKind::HayStack => (hay[v % 2], 600.0),
                PropKind::Barrel => (barrels[v % 2], 150.0),
                PropKind::Sign => (sign, 200.0),
                PropKind::Twig => (twigs[v % 3], 70.0),
                PropKind::Stones => (stones[v % 3], 55.0),
                PropKind::FencePanel => (panels[v % 3], 1e9),
                PropKind::WaterTower => (tower, 1e9),
                PropKind::Garage => (garage, 1e9),
                PropKind::SlabStack => (slabs[v % 2], 400.0),
                PropKind::RoadSlab => (road_slab, 300.0),
                PropKind::Cistern => (cistern, 600.0),
                PropKind::Gate => (gate, 600.0),
                PropKind::BusStop => (bus, 1e9),
                PropKind::LampPost => (lamp, 500.0),
                PropKind::Laundry => (laundry, 260.0),
                PropKind::Chapel => (chapel, 1e9),
                PropKind::GardenBed => (beds[v % 3], 220.0),
                PropKind::Greenhouse => (greenhouse, 500.0),
                PropKind::DryWall => (walls[v % 3], 1e9),
            };
            let m = if p.kind == PropKind::RoadSlab {
                Mat4::from_translation(p.pos - Vec3::Y * 0.015) * Mat4::from_quat(lean(p.pos, 0.035) * Quat::from_rotation_y(p.yaw + (p.pos.x * 3.3).sin() * 0.03))
            } else {
                Mat4::from_scale_rotation_translation(p.scale, Quat::from_rotation_y(p.yaw), p.pos)
            };
            let (bc, br) = r.model_bounds(id as usize);
            let smax = p.scale.max_element();
            // buildings weather differently: some bleached, some dark with damp
            let tint = if matches!(p.kind, PropKind::House | PropKind::Shed | PropKind::Banya | PropKind::Fence) {
                let k = 0.74 + 0.4 * (((p.pos.x * 7.13 + p.pos.z * 3.71).sin() * 43758.5).fract().abs());
                let w = ((p.pos.x * 1.7 - p.pos.z * 9.1).sin() * 24634.6).fract().abs();
                [k * (0.96 + 0.1 * w), k, k * (1.04 - 0.12 * w), 0.0]
            } else if matches!(p.kind, PropKind::RoadSlab | PropKind::SlabStack | PropKind::FencePanel | PropKind::Garage | PropKind::BusStop) {
                // concrete goes grey-brown with dirt and damp, slab by slab
                let k = 0.5 + 0.38 * (((p.pos.x * 5.31 + p.pos.z * 2.17).sin() * 43758.5).fract().abs());
                [k * 1.03, k, k * 0.94, 0.0]
            } else {
                [1.0, 1.0, 1.0, 0.0]
            };
            if let Some(rs) = rooms_of.borrow().get(&id) {
                crate::glow::lit(rs, m, &mut window_lights);
            }
            statics.push(StaticInst { center: m.transform_point3(bc), radius: br * smax, models: [id, id, id], inst: Instance::new(m, tint), lod_dist: [1e9, 1e9], max_dist, shadow_dist: if br * smax < 1.0 { 60.0 } else { 1e9 } });
        }
        // ---- wires: three conductors sagging from pole to pole, and a drop to each house near a pole
        {
            let poles: Vec<&PropInst> = world.props.iter().filter(|p| p.kind == PropKind::Pole).collect();
            let top = pole_half.y * 2.0 * 1.15 - 0.25;
            let mut b = crate::mesh::MeshBuilder::new();
            b.detail = 1;
            b.mat(crate::texgen::L_WHITE, crate::mesh::M_DEFAULT, crate::mesh::rgb(0.02, 0.02, 0.022), 0.55);
            let mut hang = |b: &mut crate::mesh::MeshBuilder, a: Vec3, c: Vec3, sag: f32, r: f32| {
                let pts: Vec<Vec3> = (0..=14).map(|i| {
                    let t = i as f32 / 14.0;
                    a.lerp(c, t) - Vec3::Y * (sag * 4.0 * t * (1.0 - t))
                }).collect();
                b.tube(&pts, &|_| r, 4, false);
            };
            let mut spans = 0;
            for w in poles.windows(2) {
                let (p0, p1) = (w[0], w[1]);
                let d = (p1.pos - p0.pos).length();
                if d > 60.0 {
                    continue;
                }
                // across the line, at the crossarm
                let across = |p: &PropInst| Vec3::new(p.yaw.sin(), 0.0, p.yaw.cos());
                for (k, off) in [-0.52f32, 0.0, 0.52].iter().enumerate() {
                    let a = p0.pos + Vec3::Y * (top - if k == 1 { 0.05 } else { 0.32 }) + across(p0) * *off;
                    let c = p1.pos + Vec3::Y * (top - if k == 1 { 0.05 } else { 0.32 }) + across(p1) * *off;
                    hang(&mut b, a, c, d * (0.028 + 0.006 * k as f32), 0.011);
                }
                spans += 1;
            }
            for p in &poles {
                if let Some(h) = world.props.iter().filter(|h| h.kind == PropKind::House && (h.pos - p.pos).length() < 24.0).min_by(|a, c| (a.pos - p.pos).length().total_cmp(&(c.pos - p.pos).length())) {
                    let to = (h.pos - p.pos).normalize_or_zero();
                    hang(&mut b, p.pos + Vec3::Y * (top - 0.7), h.pos - to * 3.6 + Vec3::Y * 3.3, 0.7, 0.008);
                }
            }
            if spans > 0 {
                let mesh = b.finish();
                let id = r.add_model(&ModelDesc { opaque: mesh, cutout: crate::mesh::Mesh::default() }) as u32;
                let (bc, br) = r.model_bounds(id as usize);
                statics.push(StaticInst { center: bc, radius: br, models: [id; 3], inst: Instance::new(Mat4::IDENTITY, [1.0, 1.0, 1.0, 0.0]), lod_dist: [1e9, 1e9], max_dist: 1e9, shadow_dist: 0.0 });
            }
        }
        // ---- the town's streets, pavements, pipes and wires: built where they lie
        for wm in crate::town_mesh::world_meshes(world, pole_half.y * 2.0 * 1.15 - 0.25) {
            let ids: Vec<u32> = wm.lods.iter().map(|d| r.add_model(d) as u32).collect();
            let (bc, br) = r.model_bounds(ids[0] as usize);
            let q = r.quality.tree_lod;
            statics.push(StaticInst { center: bc, radius: br, models: [ids[0], ids[1.min(ids.len() - 1)], ids[2.min(ids.len() - 1)]], inst: Instance::new(Mat4::IDENTITY, [1.0, 1.0, 1.0, 0.0]), lod_dist: [wm.lod_dist[0] * q, wm.lod_dist[1] * q], max_dist: wm.max_dist, shadow_dist: wm.shadow_dist });
        }
        // ---- what grows and lies on the forest floor: ferns in drifts, roots breaking the surface by the big trees
        let off = std::env::var("DIRT_OFF").unwrap_or_default();
        {
            let q = r.quality.tree_lod;
            let mut rng = Rng::new(77123);
            let step = 1.5f32;
            let n = (WORLD / step) as i32;
            let fern_b: Vec<(Vec3, f32)> = s_ferns.iter().map(|i| r.model_bounds(i[0] as usize)).collect();
            let mut count = 0;
            for iz in 0..n {
                for ix in 0..n {
                    let x = -HALF + (ix as f32 + rng.f()) * step;
                    let z = -HALF + (iz as f32 + rng.f()) * step;
                    let pickv = rng.f();
                    let (sc, yaw, k) = (rng.range(0.9, 1.9), rng.range(0.0, 6.283), rng.int(4) as usize);
                    if x.abs() > HALF - 4.0 || z.abs() > HALF - 4.0 {
                        continue;
                    }
                    let sp = world.splat_at(x, z);
                    let aux = world.aux_at(x, z);
                    // ferns like the shade and the forest floor, and come in drifts rather than evenly
                    let drift = crate::util::fbm2(x * 0.045 + 40.0, z * 0.045 + 40.0, 3, 911, 0);
                    let want = sp[3] * (1.0 - aux[1]).max(0.15) * crate::util::smoothstep(-0.12, 0.3, drift) * 1.5;
                    if off.contains('f') || pickv > want || sp[0] + sp[1] + sp[2] > 0.25 || aux[3] > 0.05 || world.water_level(x, z) > world.base_h(x, z) - 0.05 {
                        continue;
                    }
                    let pos = Vec3::new(x, world.base_h(x, z) - 0.02, z);
                    let m = Mat4::from_scale_rotation_translation(Vec3::new(sc, sc * rng.range(0.9, 1.3), sc), Quat::from_rotation_y(yaw), pos);
                    let (bc, br) = fern_b[k];
                    statics.push(StaticInst { center: m.transform_point3(bc), radius: br * sc * 1.3, models: s_ferns[k], inst: Instance::new(m, [1.0, 1.0, 1.0, rng.f()]), lod_dist: [11.0 * q, 30.0 * q], max_dist: 62.0 * q, shadow_dist: 22.0 });
                    count += 1;
                }
            }
            let root_b: Vec<(Vec3, f32)> = s_roots.iter().map(|i| r.model_bounds(i[0] as usize)).collect();
            let mut roots = 0;
            for t in &world.trees {
                if off.contains('r') || !matches!(t.species, Species::Spruce | Species::Pine | Species::Larch | Species::Cedar) || rng.f() > 0.55 {
                    continue;
                }
                for _ in 0..1 + rng.int(2) {
                    let k = rng.int(2) as usize;
                    let yaw = rng.range(0.0, 6.283);
                    let sc = t.scale * rng.range(0.85, 1.35);
                    // the strip runs out from the foot of the trunk and lies on the slope
                    let out = Vec3::new(yaw.cos(), 0.0, -yaw.sin()) * (0.55 * sc);
                    let (x, z) = (t.pos.x + out.x, t.pos.z + out.z);
                    let e = 0.5;
                    let nrm = Vec3::new(world.base_h(x - e, z) - world.base_h(x + e, z), 2.0 * e, world.base_h(x, z - e) - world.base_h(x, z + e)).normalize();
                    let rot = Quat::from_rotation_arc(Vec3::Y, nrm) * Quat::from_rotation_y(yaw);
                    let m = Mat4::from_scale_rotation_translation(Vec3::splat(sc), rot, Vec3::new(x, world.base_h(x, z) - 0.035 * sc, z));
                    let (bc, br) = root_b[k];
                    statics.push(StaticInst { center: m.transform_point3(bc), radius: br * sc, models: s_roots[k], inst: Instance::new(m, [1.0, 1.0, 1.0, 0.0]), lod_dist: [16.0 * q, 42.0 * q], max_dist: 95.0 * q, shadow_dist: 30.0 });
                    roots += 1;
                }
            }
            // mushrooms under the trees, anthills against the trunks of the big conifers
            let shrooms: Vec<u32> = (0..3).map(|v| r.add_model(&crate::wildlife::mushroom(v)) as u32).collect();
            let hill = r.add_model(&crate::wildlife::anthill()) as u32;
            let (mut n_shroom, mut n_hill) = (0, 0);
            for t in &world.trees {
                let big = matches!(t.species, Species::Spruce | Species::Pine | Species::Larch | Species::Cedar | Species::Birch | Species::Aspen);
                if !big || off.contains('m') {
                    continue;
                }
                let roll = rng.f();
                if roll < 0.2 {
                    let k = if matches!(t.species, Species::Birch | Species::Aspen) { if rng.chance(0.6) { 0 } else { 2 } } else { 1 + rng.int(2) as usize };
                    let a = rng.range(0.0, 6.283);
                    let d = rng.range(0.5, 2.2);
                    let (x, z) = (t.pos.x + a.cos() * d, t.pos.z + a.sin() * d);
                    if world.aux_at(x, z)[3] < 0.05 && world.water_level(x, z) < world.base_h(x, z) - 0.05 {
                        let sc = rng.range(0.8, 1.6);
                        let m = Mat4::from_scale_rotation_translation(Vec3::splat(sc), Quat::from_rotation_y(a), Vec3::new(x, world.base_h(x, z), z));
                        statics.push(StaticInst { center: Vec3::new(x, world.base_h(x, z) + 0.08, z), radius: 0.3 * sc, models: [shrooms[k]; 3], inst: Instance::new(m, [1.0, 1.0, 1.0, 0.0]), lod_dist: [1e9, 1e9], max_dist: 34.0 * q, shadow_dist: 14.0 });
                        n_shroom += 1;
                    }
                } else if roll > 0.985 && matches!(t.species, Species::Spruce | Species::Pine) {
                    let a = rng.range(0.0, 6.283);
                    let sc = rng.range(0.7, 1.25);
                    let (x, z) = (t.pos.x + a.cos() * 0.7 * sc, t.pos.z + a.sin() * 0.7 * sc);
                    // (only in the shade of the forest: out in the open, by a road or a yard, there are none)
                    let ax = world.aux_at(x, z);
                    if ax[3] < 0.02 && ax[1] < 0.6 {
                        let m = Mat4::from_scale_rotation_translation(Vec3::splat(sc), Quat::from_rotation_y(a), Vec3::new(x, world.base_h(x, z), z));
                        statics.push(StaticInst { center: Vec3::new(x, world.base_h(x, z) + 0.3, z), radius: 0.8 * sc, models: [hill; 3], inst: Instance::new(m, [1.0, 1.0, 1.0, 0.0]), lod_dist: [1e9, 1e9], max_dist: 120.0, shadow_dist: 50.0 });
                        n_hill += 1;
                    }
                }
            }
            eprintln!("forest floor: {count} ferns, {roots} root plates, {n_shroom} mushrooms, {n_hill} anthills");
        }
        // ---- a row of every scanned model, for looking them over: DIRT_SCANROW="x,z"
        if let Ok(v) = std::env::var("DIRT_SCANROW") {
            let c: Vec<f32> = v.split(',').filter_map(|t| t.parse().ok()).collect();
            let lod: usize = std::env::var("DIRT_SCANLOD").ok().and_then(|t| t.parse().ok()).unwrap_or(0);
            for (i, (name, _, _)) in crate::scan_gen::MESHES.iter().enumerate() {
                let l = crate::scan::load(name);
                let id = r.add_model(&l[lod.min(2)]) as u32;
                let (x, z) = (c[0] + (i % 8) as f32 * 3.0, c[1] + (i / 8) as f32 * 3.0);
                let unit = name.starts_with("rock") || name.starts_with("log");
                let m = Mat4::from_scale_rotation_translation(if unit { Vec3::new(if name.starts_with("log") { 2.4 } else { 0.8 }, 0.5, 0.5) } else { Vec3::ONE }, Quat::IDENTITY, Vec3::new(x, world.base_h(x, z) + if unit { 0.5 } else { 0.0 }, z));
                let (bc, br) = r.model_bounds(id as usize);
                statics.push(StaticInst { center: m.transform_point3(bc), radius: br * 2.4, models: [id, id, id], inst: Instance::new(m, [1.0, 1.0, 1.0, 0.0]), lod_dist: [1e9, 1e9], max_dist: 1e9, shadow_dist: 1e9 });
            }
        }
        if let Ok(v) = std::env::var("DIRT_ZOO") {
            let c: Vec<f32> = v.split(',').filter_map(|t| t.parse().ok()).collect();
            let mut ids: Vec<(u32, f32)> = vec![];
            for v in 0..3 {
                ids.push((r.add_model(&crate::wildlife::mushroom(v)) as u32, 0.0));
            }
            ids.push((r.add_model(&crate::wildlife::anthill()) as u32, 0.0));
            let wm = crate::wildlife::WildModels::build(r);
            for (k, id) in wm.all().iter().enumerate() {
                ids.push((*id as u32, if k == 1 { 0.05 } else if k >= 3 { 0.3 } else { 0.0 }));
            }
            for (i, (id, lift)) in ids.iter().enumerate() {
                let (x, z) = (c[0] + i as f32 * 0.7, c[1]);
                let m = Mat4::from_translation(Vec3::new(x, world.base_h(x, z) + lift, z));
                statics.push(StaticInst { center: Vec3::new(x, world.base_h(x, z), z), radius: 1.0, models: [*id; 3], inst: Instance::new(m, [1.0, 1.0, 1.0, 0.0]), lod_dist: [1e9, 1e9], max_dist: 1e9, shadow_dist: 1e9 });
            }
        }
        // ---- far terrain
        let far = add(r, props::far_terrain());
        statics.push(StaticInst { center: Vec3::ZERO, radius: 1e6, models: [far, far, far], inst: Instance::new(Mat4::IDENTITY, [1.0, 1.0, 1.0, 0.0]), lod_dist: [1e9, 1e9], max_dist: 1e9, shadow_dist: 0.0 });
        // ---- vehicle
        use crate::vehicle_mesh as vm;
        let (body_desc, body_glass) = vm::body();
        let body_idx = {
            // same concatenation as the renderer: opaque, cutout, glass
            let mut idx = body_desc.opaque.idx.clone();
            let b1 = body_desc.opaque.verts.len() as u32;
            idx.extend(body_desc.cutout.idx.iter().map(|i| i + b1));
            let b2 = b1 + body_desc.cutout.verts.len() as u32;
            idx.extend(body_glass.idx.iter().map(|i| i + b2));
            idx
        };
        let glass_start = body_desc.opaque.verts.len() + body_desc.cutout.verts.len();
        let (body_id, body_verts) = r.add_model_ex(&body_desc, &body_glass);
        let (van_desc, van_glass) = crate::van_mesh::body();
        let veh = VehicleModels {
            van_body: r.add_model_ex(&van_desc, &van_glass).0,
            ez60: crate::ez60::load(r),
            body: body_id,
            wheel: r.add_model(&vm::wheel()),
            axle_f: r.add_model(&vm::axle(true)),
            axle_r: r.add_model(&vm::axle(false)),
            shaft: r.add_model(&vm::shaft()),
            shock: r.add_model(&vm::shock()),
            spring: r.add_model(&vm::bogie_spring()),
            steering: r.add_model(&vm::steering_wheel()),
            needle: r.add_model(&vm::needle()),
        };
        let damage = BodyDamage { disp: vec![Vec3::ZERO; body_verts.len()], pristine: body_verts.clone(), verts: body_verts, idx: body_idx, glass_start, crack: [0.0; 8], dirty: false };
        let cable = {
            let mut b = crate::mesh::MeshBuilder::new();
            b.mat(crate::texgen::L_WHITE, crate::mesh::M_METAL, crate::mesh::rgb(0.25, 0.25, 0.26), 0.45);
            b.cyl(Vec3::ZERO, Vec3::X, 0.011, 0.011, 6, false, false);
            r.add_model(&ModelDesc { opaque: b.finish(), cutout: crate::mesh::Mesh::default() })
        };
        let npc_models = crate::npc::NpcModels::build(r);
        let wild_models = crate::wildlife::WildModels::build(r);
        let mut debris_models = crate::debris::DebrisModels::build(r);
        debris_models.junk = s_junk.iter().map(|j| j[0] as usize).collect();
        debris_models.twig = s_branches.iter().map(|j| j[0] as usize).collect();
        let n_models = r.model_count();
        eprintln!("scene: {} static instances, {} models in {:.2}s", statics.len(), n_models, t0.elapsed().as_secs_f32());
        Scene { statics, veh, cable, prop_static, damage, npc_models, wild_models, debris_models, falling: Vec::new(), rt_skip: Vec::new(), window_lights, n_models, buckets: (0..5).map(|_| vec![Vec::new(); n_models]).collect() }
    }

    /// Flatten a fence section that has been driven over.
    pub fn knock_down(&mut self, prop: usize, p: &PropInst, push: Vec3) {
        let si = self.prop_static[prop];
        // local z of the fence (its normal) in world space
        let nz = Vec3::new(p.yaw.sin(), 0.0, p.yaw.cos());
        let sign = if push.dot(nz) >= 0.0 { 1.0 } else { -1.0 };
        let m = Mat4::from_translation(p.pos + Vec3::Y * 0.06) * Mat4::from_rotation_y(p.yaw) * Mat4::from_rotation_x(sign * 1.45) * Mat4::from_rotation_z(0.04 * sign);
        self.statics[si].inst = Instance::new(m, [0.85, 0.85, 0.85, 0.0]);
        self.statics[si].center = p.pos;
    }

    /// Stop drawing a static prop (it has been replaced by loose parts).
    /// Models were added to the renderer after the scene was built: make room for them.
    pub fn grow(&mut self, n_models: usize) {
        self.n_models = n_models;
        self.buckets = (0..5).map(|_| vec![Vec::new(); n_models]).collect();
    }

    pub fn hide_prop(&mut self, prop: usize) {
        let si = self.prop_static[prop];
        self.statics[si].max_dist = -1e9;
        self.statics[si].shadow_dist = -1e9;
    }

    /// Upload the deformed body mesh if it changed.
    pub fn sync_damage(&mut self, r: &Renderer) {
        if self.damage.dirty {
            r.update_model_vertices(self.veh.body, &self.damage.verts);
            self.damage.dirty = false;
        }
    }

    /// Start felling a tree (index into world.trees); `push` is the direction it is knocked in.
    pub fn fell_tree(&mut self, tree: usize, push: Vec3, r: f32) {
        if self.falling.iter().any(|f| f.tree == tree) {
            return;
        }
        let dir = Vec3::new(push.x, 0.0, push.z).normalize_or(Vec3::X);
        self.falling.push(Falling { tree, axis: Vec3::Y.cross(dir).normalize_or(Vec3::Z), dir, r, rest: 1.5, t: 0.0 });
    }

    /// Animate falling trees. Returns, for each tree that just hit the ground, where it stood and
    /// the trunk now lying there (two ends and a radius).
    pub fn update_falling(&mut self, dt: f32, world: &World) -> Vec<(Vec3, Vec3, Vec3, f32)> {
        let mut landed = Vec::new();
        for f in &mut self.falling {
            if f.t >= 3.0 {
                continue;
            }
            let before = f.t;
            f.t = (f.t + dt).min(3.0);
            // accelerating fall, a small bounce at the end
            let t = &world.trees[f.tree];
            // the trunk comes down onto the ground, whatever the slope
            let len = 7.5 * t.scale;
            if before == 0.0 {
                let tip = t.pos + f.dir * len;
                let rise = world.base_h(tip.x, tip.z) + f.r - (t.pos.y + 0.15);
                f.rest = (std::f32::consts::FRAC_PI_2 - (rise / len).clamp(-0.5, 0.5).asin()).clamp(1.1, 2.0);
            }
            let k = (f.t / 1.5).min(1.0);
            let mut ang = f.rest * k * k;
            if f.t > 1.5 {
                ang -= 0.06 * (-(f.t - 1.5) * 4.0).exp() * ((f.t - 1.5) * 14.0).sin().abs();
            }
            if before < 1.5 && f.t >= 1.5 {
                let base = t.pos + Vec3::Y * 0.15;
                let along = Quat::from_axis_angle(f.axis, f.rest) * Vec3::Y;
                landed.push((t.pos, base + along * 0.4, base + along * len * 0.8, f.r));
            }
            let m = Mat4::from_translation(t.pos + Vec3::Y * 0.15) * Mat4::from_axis_angle(f.axis, ang) * Mat4::from_scale_rotation_translation(Vec3::splat(t.scale), Quat::from_rotation_y(t.yaw), Vec3::ZERO);
            let st = &mut self.statics[f.tree];
            let tint = st.inst.tint;
            st.inst = Instance::new(m, tint);
            st.radius = st.radius.max(14.0 * t.scale);
        }
        landed
    }

    /// Everything near the camera that rays should be able to hit, whether it is on screen or not.
    pub fn rt_instances(&self, cam: Vec3, dynamics: &[Dyn], out: &mut Vec<crate::rt::RtInst>, reach_k: f32) {
        out.clear();
        let flat = |i: &Instance| -> [f32; 12] {
            let m = &i.m;
            [m[0][0], m[0][1], m[0][2], m[0][3], m[1][0], m[1][1], m[1][2], m[1][3], m[2][0], m[2][1], m[2][2], m[2][3]]
        };
        for s in &self.statics {
            // hidden props, and the backdrop hills, which lie far outside the playable world
            if s.max_dist < -1e8 || s.shadow_dist <= 0.0 {
                continue;
            }
            let d = (s.center - cam).length() - s.radius * 0.5;
            // small things matter only close by
            let reach = if s.radius < 0.7 { 35.0 } else if s.radius < 2.0 { 75.0 } else { 150.0 } * reach_k;
            // (for reflections alone the small things are not worth a place in the structure)
            if reach_k < 0.9 && s.radius < 0.7 {
                continue;
            }
            if d > reach {
                continue;
            }
            // the level of detail the rasteriser draws, so that surfaces and their traced copies agree
            let lod = if d < s.lod_dist[0] { 0 } else if d < s.lod_dist[1] { 1 } else { 2 };
            // foliage always in its coarsest form: a ray has to test every leaf card it crosses
            out.push((s.models[lod], s.models[2], flat(&s.inst)));
        }
        for d in dynamics {
            if self.rt_skip.contains(&d.model) || (d.center - cam).length() - d.radius > 160.0 {
                continue;
            }
            out.push((d.model as u32, d.model as u32, flat(&d.inst)));
        }
    }

    pub fn build(&mut self, views: &Views, dynamics: &[Dyn], lists: &mut DrawLists) {
        for v in &mut self.buckets {
            for b in v.iter_mut() {
                b.clear();
            }
        }
        let cam = views.cam.pos;
        for s in &self.statics {
            let d = (s.center - cam).length() - s.radius * 0.5;
            if d > s.max_dist {
                continue;
            }
            let lod = if d < s.lod_dist[0] { 0 } else if d < s.lod_dist[1] { 1 } else { 2 };
            if views.visible(s.center, s.radius) {
                // things with a draw distance dissolve as they approach it
                let out = if s.max_dist < 1e8 { 1.0 - crate::util::smoothstep(s.max_dist * 0.8, s.max_dist, d) } else { 1.0 };
                // LODs cross-fade over a band around the switch distance instead of snapping
                const BAND: f32 = 0.08;
                let mut blended = false;
                for k in 0..2 {
                    let ld = s.lod_dist[k];
                    if ld < 1e8 && d > ld * (1.0 - BAND) && d < ld * (1.0 + BAND) && s.models[k] != s.models[k + 1] {
                        let t = (d - ld * (1.0 - BAND)) / (2.0 * BAND * ld);
                        // the coarser model comes in fully before the finer one starts to go: two models of a
                        // tree do not hang their leaves in the same places, and half of each is a tree with holes
                        // ... so the finer one stays whole to the end of the band and the coarser one grows in
                        // over it: at no moment is there a tree one can see the sky through
                        self.buckets[0][s.models[k] as usize].push(if out < 0.999 { s.inst.faded(out, false) } else { s.inst });
                        self.buckets[0][s.models[k + 1] as usize].push(s.inst.faded(t * out, true));
                        blended = true;
                        break;
                    }
                }
                if !blended {
                    self.buckets[0][s.models[lod] as usize].push(if out < 0.999 { s.inst.faded(out, false) } else { s.inst });
                }
            }
            if d < s.shadow_dist && d < views.casc_far[3] + 60.0 {
                for c in 0..4 {
                    if views.casc_update[c] && views.in_cascade(c, s.center, s.radius) {
                        // shadows do not need the detailed meshes: coarser LODs further out
                        let l = if c == 0 { lod.max(1) } else { 2 };
                        self.buckets[c + 1][s.models[l] as usize].push(s.inst);
                    }
                }
            }
        }
        for d in dynamics {
            if views.visible(d.center, d.radius) {
                self.buckets[0][d.model].push(d.inst);
            }
            for c in 0..3 {
                // (a closed cabin adds nothing to the shadow of the body around it, except on itself, close up)
                if c > 0 && d.inst.extra[3] < -0.5 {
                    continue;
                }
                if views.casc_update[c] && views.in_cascade(c, d.center, d.radius) {
                    self.buckets[c + 1][d.model].push(d.inst);
                }
            }
        }
        lists.instances.clear();
        // what the camera sees is drawn nearest first: leaves that end up hidden are then rejected by
        // depth before their texture is ever looked at
        let dist2 = |i: &Instance| -> f32 { (Vec3::new(i.m[0][3], i.m[1][3], i.m[2][3]) - cam).length_squared() };
        let mut order: Vec<(f32, usize)> = Vec::new();
        for m in 0..self.n_models {
            let b = &mut self.buckets[0][m];
            if b.is_empty() {
                continue;
            }
            if b.len() > 1 {
                b.sort_by(|a, c| dist2(a).total_cmp(&dist2(c)));
            }
            order.push((dist2(&b[0]), m));
        }
        order.sort_by(|a, c| a.0.total_cmp(&c.0));
        for v in 0..5 {
            lists.items[v].clear();
            let n = if v == 0 { order.len() } else { self.n_models };
            for k in 0..n {
                let m = if v == 0 { order[k].1 } else { k };
                let b = &self.buckets[v][m];
                if b.is_empty() {
                    continue;
                }
                let first = lists.instances.len() as u32;
                lists.instances.extend_from_slice(b);
                lists.items[v].push(DrawItem { model: m, first, count: b.len() as u32 });
            }
        }
    }
}

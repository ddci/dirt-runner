<div align="center">

# DIRT RUNNER

**An off-road driving simulator set in a run-down forest town, built from scratch in Rust on its own small engine.**

Heavy 6x6 truck · deformable mud · a town and a village · hardware ray tracing · no game engine

![Rust](https://img.shields.io/badge/Rust-2021-b7410e?logo=rust&logoColor=white)
![wgpu](https://img.shields.io/badge/wgpu-30-4b6bfb)
![Metal · Vulkan · DX12](https://img.shields.io/badge/Metal%20%C2%B7%20Vulkan%20%C2%B7%20DX12-supported-2f855a)
![Code](https://img.shields.io/badge/code-~23k%20lines-555)

<img src="docs/screenshots/hero.jpg" alt="The blue 6x6 truck on the main street of the town" width="100%">

</div>

---

## What it is

You drive an original heavy bonneted 6x6 truck through a small
village deep in the forest and the woods around it. The ground is soft. Wheels dig ruts that stay, mud cakes on the body,
rivers have to be forded, and fences give way when you hit them hard enough. You start in Sosnovka, a run-down small town of panel blocks, brick houses and a boiler-house chimney, haul logs from the sawmill to the
village, tow a trailer, winch yourself out of trouble and drive through the night by the light of the street lamps.

Everything is written by hand: the renderer, the vehicle physics, the world generator, the props and trees, the
particles and the HUD font. The only large dependency is [wgpu](https://wgpu.rs). No Unity, Unreal or Bevy.

<table>
  <tr>
    <td width="50%"><img src="docs/screenshots/street.jpg" alt="Driving down the town street past a panel block and brick houses"></td>
    <td width="50%"><img src="docs/screenshots/van.jpg" alt="The forward-control 4x4 van"></td>
  </tr>
  <tr>
    <td align="center"><sub>The town street: patched asphalt, heating mains, a five-storey panel block</sub></td>
    <td align="center"><sub>The second vehicle: a round forward-control 4x4 van (press <kbd>V</kbd>)</sub></td>
  </tr>
  <tr>
    <td width="50%"><img src="docs/screenshots/night.jpg" alt="The town at night lit by street lamps and windows"></td>
    <td width="50%"><img src="docs/screenshots/mud.jpg" alt="The truck throwing mud in a forest rut"></td>
  </tr>
  <tr>
    <td align="center"><sub>Night: street lamps come on at dusk and windows light up</sub></td>
    <td align="center"><sub>Out of town: ruts that stay, lumps and sheets of mud off the tyres</sub></td>
  </tr>
</table>

<div align="center">
<img src="docs/screenshots/truck.jpg" alt="The truck from behind: number plate, reflectors, stencilled tailboard" width="100%">
<sub>A used truck: plates, stencils, bolts, weathered tyres with their maker's lettering, lamps of real glass.</sub>
</div>

---

## Features

### 🚛 Vehicle dynamics
- **6-DOF rigid body** with long-travel suspension on six wheels
- **Bristle tyre model on deformable soil.** Grip depends on what is under the tyre and how wet it is.
- **Full drivetrain:** diesel engine, clutch, gearbox, transfer case with low range, open and locked differentials,
  switchable all-wheel drive
- **Water:** fords are real obstacles. Drown the air intake and the engine is in trouble.
- **Crash damage** on the truck and a winch to pull yourself out
- **Trailer** with its own rigid body on two wheels, coupled by a stiff spring. It drags in mud, swings out on a
  slide and jack-knifes in reverse.
- **Second vehicle:** a forward-control 4x4 van with its own body, mass, engine and suspension

### 🌲 A living world
- **Procedurally generated terrain:** height field, roads, a river, material maps and object placement
- **Ground that remembers.** A high-resolution deformation layer follows the truck, and the wheels dig ruts into it.
- **Forest vegetation:** spruce, pine, birch, saplings, bushes and dead trees, each with three levels of detail
- **Village:** log houses with rusting, moss-covered roofs, sheds, fences, a well, a bridge, gardens and washing lines
- **Old depot yard:** concrete fence panels, a water tower, a garage, slab stacks and a fuel cistern
- **Scanned props:** CC0 photogrammetry scans from [Poly Haven](https://polyhaven.com) (barrels, crates, generators,
  lamp posts, power poles, concrete barriers, gas bottles), each with three levels of detail
- **Power lines** that sag from pole to pole and drop down to the houses
- **Village life:** people strolling, chopping wood and sitting on benches, plus chickens and a dog
- **Wildlife:** squirrels on the trunks, hares in the undergrowth, small birds, a hawk overhead, butterflies

### 💥 Physics of everything
- Fences hold until they break, then fly apart into planks
- Barrels, tyres, crates, branches and the cargo in the bed are **rigid bodies** with impulse-based contacts against
  the terrain, the moving truck and each other
- Poles, concrete blocks and the tarp-covered car stop the truck. Garden beds don't.
- **Interactive water:** a wave simulation that follows the truck. Wheels, the hull and spray disturb it, and churned-up
  silt clouds the water.
- **Particles:** mud flung by the tyres, water spray, dust and exhaust smoke

### 🎨 Rendering
- Custom **wgpu** renderer on Metal, Vulkan and DX12
- Physically based lighting, cascaded shadow maps, volumetric fog, MSAA and post-processing
- **Hardware ray tracing** through wgpu ray queries:
  - `mirrors`: traced reflections
  - `low`: hybrid mode that adds sun shadows and bounce light for a quarter of the pixels each frame, then
    accumulates and filters
  - `high`: the same for every pixel
- **Full day/night cycle** with a dynamic sky, layered clouds, rain and wet surfaces. At dusk the eight nearest street
  lamps really light the street and glow in the fog.
- **Procedural textures**, generated at start-up, mixed with CC0 photo textures
- **Grass** that sways in the wind and lies flat in the wheel tracks; mud that builds up on the body and is washed off in water
- **Automatic quality:** picks a preset and render scale for your GPU

### 🔊 Audio
- **Synthesised** engine, tyres in mud, water and wind, all driven by the simulation
- Recorded forest and village ambience

### 📦 Gameplay
- **Delivery missions:** fetch logs from the sawmill yard and take them to places around the village, guided by a
  pillar of light
- Day/night and weather you control, several camera modes and a pause menu

---

## Controls

| Key | Action | Key | Action |
|---|---|---|---|
| <kbd>W</kbd> <kbd>A</kbd> <kbd>S</kbd> <kbd>D</kbd> / arrows | Drive and steer | <kbd>Space</kbd> | Handbrake |
| <kbd>Q</kbd> / <kbd>E</kbd> | Gear down / up | <kbd>F</kbd> | Lock differentials |
| <kbd>G</kbd> | All-wheel drive | <kbd>X</kbd> | Winch |
| <kbd>J</kbd> | Hitch / unhitch trailer | <kbd>U</kbd> | Strap the cargo |
| <kbd>B</kbd> | Repair | <kbd>R</kbd> / <kbd>Backspace</kbd> | Reset / respawn |
| <kbd>V</kbd> | Swap truck ↔ van | <kbd>C</kbd> | Next camera |
| <kbd>L</kbd> | Headlights | <kbd>N</kbd> | Change weather |
| <kbd>T</kbd> / <kbd>Y</kbd> | Time forward / back | <kbd>K</kbd> | Cycle ray tracing mode |
| <kbd>H</kbd> | Help | <kbd>F1</kbd> | Hide HUD |
| <kbd>F2</kbd> | Debug views | <kbd>F11</kbd> | Fullscreen |
| <kbd>Esc</kbd> | Pause menu | | |

Mouse: orbit the camera. Wheel: zoom.

---

## Build and run

```bash
# Rust stable, https://rustup.rs
cargo run --release
```

Useful flags (`--help` lists them all):

```bash
dirtrunner --windowed --size 1920x1080      # windowed instead of borderless fullscreen
dirtrunner --quality ultra                  # low | medium | high | ultra
dirtrunner --rt high                        # auto | off | mirrors | low | high
dirtrunner --vehicle van --hour 21          # start in the van, at night
dirtrunner --rain 0.8 --trailer             # settled rain, trailer coupled
dirtrunner --bench 150 --gpu-prof           # headless benchmark with per-pass GPU times
dirtrunner --shot frame.png --size 2560x1440 --nohud   # render one frame off-screen and exit
```

Packaging:

```bash
tools/package-macos.sh          # universal (Intel + Apple Silicon) DirtRunner.app in dist/
tools/build-windows-cross.sh    # Windows build from macOS
```

---

## Performance

Apple M4 Pro (16 GPU cores), Metal, 2560x1440, preset `high`, MSAA 4x:

| Scene | `--rt off` | `--rt low` (hybrid) | `--rt high` (full) |
|---|---|---|---|
| Village | 47 fps | 36 fps | 20 fps |
| Forest | 41 fps | 32 fps | 13 fps |
| Rain | 38 fps | 30 fps | 12 fps |

Full figures and a breakdown of where the time goes are in [`docs/graphics_benchmarks.md`](docs/graphics_benchmarks.md).

---

## How it's built

```
src/
├── main.rs            window, input, CLI, event loop
├── game.rs            simulation step, missions, menu, frame submission
│
├── vehicle.rs         6x6 dynamics: rigid body, suspension, tyres, drivetrain, water, damage
├── trailer.rs         towed trailer, coupled to the hitch
├── debris.rs          small rigid bodies: cargo and everything knocked loose
├── terrain.rs         world maps + deformation layer the wheels dig into
├── ripple.rs          interactive water surface simulation
│
├── world.rs           procedural world: height field, roads, river, placement, colliders
├── trees.rs           procedural forest vegetation, 3 LODs
├── props.rs/props2.rs procedural village, forest and industrial props
├── scan.rs            scanned CC0 models (generated by tools/import_scans.py)
├── vehicle_mesh.rs    the truck, built in code
├── van_mesh.rs        the van: one skin swept from tail to nose
├── npc.rs             villagers and animals
├── wildlife.rs        forest animals around the camera
│
├── render.rs          renderer: GPU resources, passes, frame orchestration
├── render_fx.rs       grass, water, particles, HUD layers
├── rt.rs              acceleration structures for hardware ray tracing
├── texgen.rs          procedural material textures
├── env.rs             time of day, sun, sky, fog, wind
├── particles.rs       mud, spray, dust, smoke
├── audio.rs           synthesised engine and environment sound
├── hud.rs             2D batcher with a distance-field stroke font
└── shaders/           WGSL: terrain, mesh, grass, water, sky, lighting, ray tracing, post
```

More on the renderer in [`docs/rendering_changes.md`](docs/rendering_changes.md) and
[`docs/graphics_audit.md`](docs/graphics_audit.md).

---

## Assets and credits

- Photo textures and scanned models: [Poly Haven](https://polyhaven.com), **CC0**. Sources are listed in
  `assets/textures/SOURCES.txt` and `assets/sounds/SOURCES.txt`.
- Everything else (truck, van, houses, trees, terrain and most textures) is generated in code.

## License

Code: MIT, see [LICENSE](LICENSE). Textures and scanned models are CC0 from Poly Haven and ambientCG; sources are listed in `assets/textures/SOURCES.txt`.

<div align="center">
<sub>Built with Rust, wgpu and a lot of mud.</sub>
</div>

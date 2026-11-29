# Rendering changes

What was added on top of commit `e3cdec8`. Everything here was run on an Apple M4 Pro (Metal). Nothing here
has been run on Windows or on any other GPU.

## Summary

| Change | State |
|---|---|
| wgpu 29.0.4 -> 30.0.1 | Done. Rasterised image is bit-identical before and after |
| Acceleration structures for the scene | Done |
| Ray-traced sun shadows | Done (two modes) |
| Ray-traced one-bounce indirect light | Done |
| Temporal accumulation + edge-aware filter | Done |
| Ground contact shadows (screen space) | Done |
| Debug views, GPU stage timing | Done; timing is indicative only on Apple GPUs |
| Ray-traced reflections | Experimental, off by default (`--rt-reflections`) |
| Path tracing mode | Not done |
| Upscalers (DLSS, FSR), TAA | Not done |
| Terrain, vegetation, water, vehicle asset work | Not touched in this pass |

## How to use it

| | |
|---|---|
| `--rt auto` (default) | Traced reflections only, on Apple M3 and later; off elsewhere (see the third pass below) |
| `--rt mirrors` | Traced reflections on water, glass and polished metal |
| `--rt off` | The old renderer, unchanged. The ray query feature is not even requested from the GPU |
| `--rt low` | Hybrid mode |
| `--rt high` | Full mode |
| `--rt-shadows-only` | Traced sun shadows without the bounce light |
| `--rt-reflections` | Experimental mirror rays in the surface shaders |
| `K` in game | Cycle off -> reflections -> reflections + low -> reflections + high |
| `F2` / `--debug-view N` | Albedo, normals, roughness, metallic, sun shadow, indirect light, reflections, ambient occlusion, wetness |
| `F3` / `--gpu-prof` | GPU time per stage |

## The two modes

**Hybrid (`low`).** The traced buffers are half the screen each way. Each of their pixels looks at a
different one of its four screen pixels every frame. Rays hit solid geometry only; foliage keeps its
shadow-map shadows, and the final shadow is the darker of the two. A sun ray is skipped where the shadow map
already says "dark". This is the mode meant for playing on a laptop.

**Full (`high`).** Every screen pixel is traced every frame, and foliage is traced leaf by leaf: each leaf
card a ray crosses is tested against its texture. Shadow maps are not consulted. On the M4 Pro this is a
screenshot mode (12-20 fps at 1440p).

## How it works

- **Scene** (`src/rt.rs`). Each model gets up to two bottom-level structures, built on first use from the
  same vertex and index buffers the rasteriser draws: the opaque part (marked opaque) and the cut-out foliage
  part. The top level is rebuilt every frame from everything within 35-150 m of the camera depending on size,
  on screen or not, so the truck, loose objects and falling trees need no special handling. Foliage is always
  traced at its coarsest level of detail.
- **Terrain.** The clipmap has no mesh, so the traced ground is a separate static 512x512 grid of the
  undeformed height field, lowered by 0.5 m. Rays start on the real, deformed surface and must never begin
  under their own floor. Consequence: ruts and berms do not cast traced shadows; the contact shadows cover
  that scale.
- **Material tables.** One 32-bit record per triangle (colour 5:6:5, octahedral normal 8:8) and UVs for
  foliage triangles, in storage buffers. A ray hit is shaded from these plus the shadow cascades and the
  sky: no second ray.
- **Screen pass** (`src/shaders/rt_pass.wgsl`). Runs after the depth pre-pass. Per traced pixel: one ray to a
  random point on the sun's disc (penumbra widens with distance from the occluder) and one cosine-weighted
  bounce ray. Then reprojection against last frame with depth rejection and neighbourhood clamping, a 3x3
  filter, and a wide 3x3 filter for the bounce light only.
- **Use in shading** (`shade()` in `lighting.wgsl`). Sun visibility replaces the cascade lookup; the bounce
  light replaces `ambient * baked sky visibility * SSAO`. The lookup blends the four nearest traced pixels by
  depth agreement, which is also the upsampling in hybrid mode.
- **Fallback.** `rt_off.wgsl` supplies inert functions with the same names. With `--rt off`, or on a GPU
  without ray queries, the shaders compile to what they were before.

## Things found on the way

- **A fragment shader that contains a ray query is several times slower on Apple GPUs even if the query never
  runs.** With queries in every lit shader the frame went from 12 ms to 78 ms at 720p, and at 1440p the GPU
  gave up on frames altogether (black image, nonsense frame times). That is why only the screen pass traces,
  and why reflections in the surface shaders are an opt-in experiment.
- **Depth-derived normals are poor on grass and leaves.** The bounce hemisphere is tilted towards the sky to
  compensate, and foliage keeps 60 % of its old ambient term. A G-buffer normal would remove both crutches.
- **Screen-space contact shadows cannot be used on foliage**: every neighbouring leaf reads as an occluder.
  They are limited to within 10 cm of the ground.

## Known limitations

- Indirect light is one bounce, and the hit point's own ambient is estimated from the baked sky-visibility
  map, not traced.
- Leaf cards are solid sheets that pass half the light as far as the bounce ray is concerned.
- Grass, particles and water are not in the traced scene: they receive traced light but do not cast or bounce
  it.
- Headlights are not traced: at night the modes differ only in the sky's bounce light.
- After a camera cut the accumulated light takes about half a second to settle.
- Ray queries are an experimental wgpu feature. Since the second pass (below) ray tracing starts switched off.
- GPU stage timing: on tile-based GPUs the stages of a frame overlap in time, so the per-stage numbers do not
  add up to the frame time and a stage occasionally reads zero.

## Files

- New: `src/rt.rs`, `src/shaders/rt_on.wgsl`, `rt_off.wgsl`, `rt_norays.wgsl`, `rt_fetch.wgsl`, `rt_pass.wgsl`.
- Changed: `src/render.rs` (targets, passes, profiler, shader assembly), `src/shaders/lighting.wgsl`
  (`shade()`), `common.wgsl` (uniforms), `water.wgsl`, `terrain.wgsl`, `src/main.rs` (device features,
  switches, keys), `src/scene.rs` (instance list for the rays), `src/game.rs` (HUD), `Cargo.toml`.

## Second pass: what is in the picture, not how it is lit

Ray tracing changed little that could be seen. The second pass went after the things that did look wrong:
flat tree crowns, pastel foliage and blocky models. Checked on the M4 Pro only.

| Change | State |
|---|---|
| Trees rebuilt: trunk, boughs and twigs as geometry, hundreds of small sprigs of leaves or needles at true size | Done for spruce, pine, birch, larch, cedar, aspen, rowan, saplings |
| Light inside a crown baked per vertex from the crown's own leaf density | Done |
| Foliage colour taken from the photographs as they are (no flattening, far less normal rounding) | Done |
| Scanned models (Poly Haven, CC0): 16 rocks, 2 stumps, 2 fallen trunks, 3 dry branches, root plates, 4 ferns, 4 shrubs | Done, three levels of detail each |
| Ferns in drifts over the forest floor, roots by the big trees | Done (about 18,000 ferns, 10,000 root strips) |
| People, dog and chickens as smooth skins instead of boxes and cylinders | Done; still simple figures |
| More haze and stronger sun shafts under the canopy | Done |
| Tyres, wheels, houses, fences, poles | Not touched |
| The full-size scanned fir and pine (8 and 17 million triangles) | Downloaded and inspected, not used: see below |

### How the scans get in

`tools/import_scans.py` reads the glTF downloads, normalises each model to what the game expects (a unit lump
for stones, a unit length for logs, feet on the ground for plants), makes three levels of detail (quadric edge
collapse that keeps the texture seams for solid things; fewer, larger leaves for plants), writes
`assets/scans/*.tm` and the textures, and generates `src/scan_gen.rs`. `src/scan.rs` loads them. Materials go
into the same texture arrays as everything else, after the built-in layers.

### Trees

`src/trees.rs` plans a tree once (skeleton, and where each sprig hangs) and builds three models from the plan.
The sprig textures are sheets of four small sprays composed from photographed twigs and leaves
(`tools/make_foliage.py`). The far model uses a few large cards with the earlier whole-spray textures.

The scanned fir and pine were not used directly: their needles are half a million separate twig cards, and
any share of them small enough to draw has to be scaled up until the needles look like straw. Baking their
boughs into card textures (with normals and depth) is the proper route and is not done.

### Cost

The new forest costs geometry, not pixels: Apple's tile-based GPU pays per triangle. After cutting the far
models down, drawing nearest first and using one shadow tap for leaves, the frame rate at this Mac's automatic
settings is 54 / 44 / 40 fps (village / forest / rain) against 60 / 53 / 48 before, with ray tracing off in both.

## Third pass: reflections where they show, grass to the distance, a forest with animals in it

Checked on the M4 Pro only.

| Change | State |
|---|---|
| Ray-traced reflections for water, glass and polished metal only ("mirror pass") | Done; on by default on Apple M3 and later |
| White single-pixel flashes | Two causes found and fixed; a residue of leaf shimmer remains |
| Grass drawn about three times further | Done (a second, coarser ring of clumps) |
| Squirrels, hares, small birds, a hawk, butterflies | Done; simple behaviour, no sounds of their own |
| Mushrooms and anthills | Done (about 2,900 and 160) |
| Every round shape built with twice the sides; a new tyre tread | Done |
| Houses, fences, the truck's body panels | Geometry unchanged apart from the rounder cylinders |

### The mirror pass

The earlier finding stands: on Apple GPUs a fragment shader that contains a ray query is slow even where it
casts none. So the surfaces that need a mirror ray are drawn a second time, alone, into a half-resolution
buffer with a shader that does nothing but cast it: the water grid (dry land is thrown away in the vertex
shader), the glass of every model in view, and the polished metal of models that have any (the truck's
mirrors). The ordinary water, glass and metal shaders then read that buffer wherever their screen-space
reflection finds nothing. Leaf cards are taken as half-transparent sheets by these rays. The scene structure
is rebuilt every third frame and holds only what is within about half the usual distance.

Limits: the reflected scene is shaded from one colour per triangle plus sun and sky, so a traced reflection
is plainer than the screen-space one it falls back from; puddles on the road are terrain, not water, and
still use screen-space reflections only.

### The white flashes

- A Fresnel term raised a number that could be a hair below zero to a power. The result was not a number,
  and such a pixel came out white for one frame, with a bloom halo. Fixed in every shader that had it, and
  anything that is not a number is now stopped before it reaches the picture or the bloom.
- A leaf seen edge-on took a runaway specular highlight. The visibility term is now bounded, the highlight
  of foliage capped, and highlights are widened where the normal changes faster than the pixels.

Measured as pixels that jump by more than a third of the range for one frame in a still forest view with
wind: 23 (18 with a glow round them) before, 7 (2) after. What remains is sunlit leaves a pixel wide moving
past dark ones; removing that needs temporal anti-aliasing.

## Fourth pass: a lived-in village, a second vehicle, everything solid

Checked on the M4 Pro only. The game is now called Dirt Runner (binary `dirtrunner`).

| Change | State |
|---|---|
| Scanned props (Poly Haven, CC0): power poles, street lamps, road blocks, a car under a tarpaulin, drums, tyres, crates, gas bottles, a generator, benches and more: 34 kinds, about 300 placed | Done |
| Wires sagging from pole to pole and down to the houses; poles and lamp posts that lean | Done |
| Street lamps that light up at dusk (the eight nearest are real lights, and glow in the mist) | Done; they cast no shadows |
| Headlamp shadows (one shadow map shared by both lamps) | Done |
| Everything can be run into: loose things become physical bodies when touched, fixed ones stop the truck, a fence holds until it breaks | Done; pebbles are still only decoration |
| A second vehicle, a 4x4 van (`V` in game, `--vehicle van`) | Done; it has no damage model and carries no load |
| Fair-weather sky: cumulus with lit rims and shaded bases under a layer of cirrus; the game starts in mid-afternoon | Done |
| Tin roofs rust, streak and gather moss; no two buildings the same shade | Done |
| Cab interior fittings, chrome, silvered mirrors, a dry cab in the rain | Done |

The two vehicles share one simulation. What differs between them (dimensions, mass, engine, collision
shape, where the eyes and the lamps are) is a `Spec` in `src/vehicle.rs`. The van has two axles: its third
simulated axle lies on top of its second and carries half the rear load.

Two rounds of outside review of screenshots (a separate model, asked for defects only) drove the last
changes: less haze, levels of detail that never leave a tree half transparent, lamps that are off by day,
lit windows at night, rust on the van kept to its sills. Still open from those reviews: the depot yard's
ground is one even gravel, the road texture reads as cobbles close up, far broadleaf crowns are too round.

## Fifth pass: a town to start in, mud that flies, lights seen from afar, things that carry their markings

Checked on the M4 Pro only, and only in headless screenshots. Frame rates for this pass are **not measured**:
the last clean figure (41 fps at the usual settings in the village) is from before the town went in, and when
the final build was timed something else on the machine was using the GPU (the previous build ran at the same
17 to 21 fps beside it).

| Change | State |
|---|---|
| A small town, Sosnovka, north of the main road: an asphalt street with potholes, kerbs and a slab pavement, a five-storey panel block, three two-storey houses, a shop, garages, a boiler house with its chimney, heating mains, signs, parked cars, about 18 street lamps. The game starts there (`DIRT_SPAWN=village` gives the old start) | Done; no workshop or petrol pump; town signs and frames are solid but do not break |
| Mud thrown by the wheels: lumps are solid tumbling bodies, torn sheets of slop come off the tread and break up, mud is squeezed out sideways as a wheel sinks and bursts out when it drops into a rut | Done |
| Lights as points of glare, drawn after the fog: every street lamp, lit windows from a distance, the truck's own lamps, lights of settlements and a mast beyond the map | Done; street lamps still cast no shadows |
| Sun shadows: softer the further the caster stands above the ground, a short screen-space march for contact, 2048 maps at medium quality | Done |
| Grade: firmer contrast with real blacks, livelier colour, warm light; rain keeps the foreground clear and the sky structured | Done |
| Vehicle lamps: a silvered bowl and bulb behind real glass (clear ribbed lenses, red and amber tail lenses) | Done |
| The truck as a used thing: weathered tyres with softened lugs and the maker's lettering, scratches, scuffs and shallow dents, a detailed axle and prop shaft, rubber mud flaps, a barred grille, timber with grain, bolts, number plates, stencils, a maker's plate | Done; the van got lamps, chrome and plates only |
| Lettering sheet (`L_DECALS`): tyre markings, plates, stencils, house numbers, notices. All names and numbers are invented | Done; parked cars have no plates yet |

Three outside reviews of screenshots drove this pass: one comparing against official GTA VI stills (tone,
night lighting, distant lights, wet weather, dirt layers), one listing defects, one listing the small
real-world details that were missing. Still open from them: alpha-tested foliage shows a dither halo against
a bright sky; far broadleaf crowns are still blobs; downpipes end in the ground with no stain; walls are
evenly dirty; no litter, drain grilles or manhole lettering; mud on the mud flaps is an even speckle.

## Sixth pass: street lamps that are lit as far as they can be seen, a proper parked saloon

Checked on the M4 Pro in headless screenshots and headless benchmarks (1920x1080, high, in the town street).

Street lamps used to light the ground only from the eight nearest the camera, so a pool of light switched on in
front of the vehicle as it drove. Now every lamp lights the ground at any distance, by three means that each
do what they are cheapest at:

| Part | What it does | Cost |
|---|---|---|
| Lamp grid | All lamps (23 now, room for 96) are sorted once into a 32 x 32 grid over the world, eight to a cell. A pixel looks up its cell and works out only the lamps that reach it, in full, with highlights on wet and polished surfaces. Used within 60 m of the camera, faded out by 95 m | Independent of the number of lamps |
| Baked lamp light | A 1024 x 1024 map of the ground, baked when the world is built (about 50 ms): the light of all lamps on level ground, and how much of it buildings and fences let through. Far pixels take their lamplight from it with one look-up; near pixels use it as the lamps' shadows; the mist takes its glow under the lamps from it. Re-baked locally when a lamp is knocked down | One texture fetch |
| Vehicle shadow | The vehicle moves, so it cannot be baked: a short march past the box of its body towards each lamp gives it a soft shadow under every lamp | Only near the vehicle |

Rough, dull surfaces (brick, plaster, dry ground) take lamplight as plain matt surfaces and skip the highlight.
Measured at night: 34.2 ms a frame with the lamps, 32.6 ms with them put out (`DIRT_DBG=L`), so all of the
above costs about 1.6 ms; the first working version cost 3.2 ms. By day the same view takes 31.1 ms.

Not done: lamp shadows from trees and from other moving things (the trailer, loose objects); a fence panel
that is knocked down keeps its baked shadow; the lamps do not flicker in the far, baked zone.

The parked car was a rounded box with a box on top. It is now a small saloon of the 1960s skinned over
sections along its length (`src/car_mesh.rs`): wheel openings cut into the body, a fin on each rear wing,
bowed screens of real glass in rubber, thin pillars, an interior (seats, dash, steering wheel), chrome bumpers
with overriders, mouldings, door handles, a mirror, an aerial, number plates, lettered tyres, a few dents.
Three variants: two round lamps and upright tail lamps; square lamps and tail lamps on their side; four lamps
and a roof rack. It carries no real maker's name or badge.

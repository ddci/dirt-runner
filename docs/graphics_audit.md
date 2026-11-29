# Graphics audit

State of the renderer before the ray tracing work (commit `e3cdec8`), from reading the code and running it.

## Engine

- Own engine, no framework: `wgpu` (was 29.0.4) + `winit` 0.30, WGSL shaders, `glam`.
- Backends: Metal on macOS, Vulkan preferred over DX12 on Windows (`src/main.rs`, `create_device`).
- All geometry and most textures are generated in code at start-up; photo textures (CC0) are embedded in the binary.
- One renderer (`src/render.rs`, `src/render_fx.rs`), forward shading, about 3,000 lines of WGSL in `src/shaders/`.

## Frame, as it was

1. Four shadow cascades into a depth array (far two refreshed every 2nd / 4th frame).
2. Depth pre-pass, MSAA 4x, alpha-to-coverage for foliage.
3. Linear depth, half-resolution SSAO, depth-aware blur.
4. Forward HDR pass (`Rgba16Float`, MSAA 4x): terrain clipmap, instanced meshes, grass, sky.
5. Transparent pass: water (screen-space reflection + refraction), glass, particles.
6. Half-resolution volumetric fog with sun shafts and headlight cones, bloom, ACES tone mapping, FXAA.

## Classification

| Feature | State |
|---|---|
| Linear HDR pipeline, sRGB texture handling | Working |
| Metallic-roughness PBR, GGX, Smith, Schlick, clear coat | Working |
| Tone mapping (ACES), bloom, FXAA, MSAA 4x | Working |
| Cascaded shadow maps, 3x3 PCF | Working, but fixed-width penumbra, no contact shadows, bias visible on thin things |
| Ambient light | Inadequate: analytic sky gradient times a baked "sky visibility" map and SSAO. No bounce light, no colour bleeding, nothing reacts to moving objects |
| Reflections | Inadequate: analytic sky plus screen-space rays; anything off screen is replaced by a painted forest band |
| Image-based lighting from HDR environment maps | Missing (sky is analytic) |
| Terrain: splat + detail maps, height blending, 5 cm deformation layer, wetness, puddles | Working |
| Terrain displacement of the material itself (parallax / tessellation) | Missing; relief comes from the deformation layer only |
| Vegetation: instancing, 3 LODs with cross-fade, wind, 12 grass types | Working; trees are crossed cards, which is the main thing between this and reference A |
| Water: Fresnel, SSR, refraction, flow, ripple simulation, foam | Working |
| Sky and atmosphere: analytic sky, height fog, volumetric shafts, weather | Working; not a physical atmosphere model |
| Temporal anti-aliasing / upscaling (TAA, FSR, DLSS) | Missing. Render scale + bilinear upscale only |
| Exposure adaptation | Missing: exposure is set from time of day |
| Hardware ray tracing | Missing |
| GPU profiling | Missing: only a whole-frame benchmark |
| Debug views | Missing: only `DIRT_DBG` switches that turn passes off |

## Constraints found

- **Ray tracing support in the pinned wgpu.** wgpu 29 exposes ray queries, but its Metal shader backend cannot
  step through candidate hits (`RAY_QUERY_MODERN_SUPPORT = false` in naga 29): alpha-tested foliage cannot be
  traced. wgpu 30 implements it. The upgrade needed five small call-site changes and produced a bit-identical
  image (mean absolute difference 0.000 over a 2560x1440 frame).
- **Ray queries are an experimental wgpu feature** and must be requested with an explicit unsafe opt-in.
- **Apple GPUs:** a fragment shader that contains a ray query runs several times slower even when the query is
  never executed (measured, see `graphics_benchmarks.md`). Rays therefore cannot simply be added to the
  forward shaders.
- **No normals outside the forward pass.** There is no G-buffer; a screen pass has depth only.
- **Terrain is not a mesh.** It is a clipmap displaced in the vertex shader from two textures, so it has no
  vertex buffer to build an acceleration structure from.
- **DLSS / FSR / Nsight** are not usable here: no SDK integration exists for wgpu, and the development machine
  is a Mac. Not attempted.

## Baseline

Apple M4 Pro, 2560x1440, preset `high`, MSAA 4x, native resolution:

| Scene | Frame time | FPS |
|---|---|---|
| Village | 22.7 ms | 44.0 |
| Forest mud road | 25.8 ms | 38.8 |
| Forest mud road, rain | 27.8 ms | 36.0 |

Frame-time percentiles and VRAM use were not recorded: the benchmark reports a mean, and wgpu exposes no
memory counter on Metal.

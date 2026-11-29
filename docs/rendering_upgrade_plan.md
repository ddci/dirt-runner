# Rendering upgrade plan

Ordered by visible gain per unit of risk. "Done" means implemented and checked on the M4 Pro; see
`rendering_changes.md` for what each item actually is.

## Done in this pass

1. Baseline: eight fixed scenes, 1440p benchmark.
2. wgpu 29 -> 30 (needed for alpha-tested geometry in ray queries on Metal).
3. Acceleration structures for the whole scene, rebuilt per frame.
4. Ray-traced sun shadows with a real penumbra, plus screen-space contact shadows.
5. One-bounce ray-traced indirect light replacing the baked sky-visibility term and SSAO.
6. Temporal accumulation and an edge-aware filter for both.
7. Two modes (`low` hybrid, `high` full) and the untouched rasterised path as fallback.
8. Debug views (F2), GPU stage timing (F3 / `--gpu-prof`).

## Next, in this order

1. **A thin G-buffer** (normal + roughness written in the depth pre-pass). Removes the depth-derived normals
   that limit the traced passes on grass and foliage, and makes item 2 possible.
2. **Ray-traced reflections in the screen pass** instead of in the surface shaders: one mirror ray per glossy
   pixel, traced in the same pass as the shadows. This is what keeps them affordable on Apple GPUs.
3. **Temporal anti-aliasing with upscaling.** The traced passes already reproject; a full TAA resolve would
   replace MSAA 4x + FXAA, which costs more than everything else in the frame, and allow rendering below
   native resolution without the current blur.
4. **Tree geometry.** Real branch and leaf-cluster meshes for the nearest level of detail. This, not lighting,
   is the largest remaining gap to reference A.
5. **Terrain material displacement** (parallax occlusion on the nearest clipmap level) for stones and roots.
6. **Sky as an environment map** rendered once per time-of-day step, with a proper irradiance fit, replacing
   the analytic gradients in both the rasterised and traced paths.

## Not planned

- **Path tracing mode.** A reference mode is feasible on top of what exists (the bounce ray is already a
  one-sample path), but without a G-buffer and with card foliage it would show the limits of the assets more
  than it would improve the image. Revisit after items 1 and 4.
- **ReSTIR.** There is one sun and two headlights; there is nothing for reservoir sampling to choose between.
- **DLSS / FSR / Ray Reconstruction.** No wgpu integration exists.

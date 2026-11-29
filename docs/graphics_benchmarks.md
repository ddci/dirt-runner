# Graphics benchmarks

Apple M4 Pro (16 GPU cores, 24 GB), macOS, Metal, wgpu 30.0.1. Headless benchmark: 120-150 frames of driving,
mean frame time including the wait for the GPU. No other copy of the game running. One run each; repeat runs
of the same configuration differed by up to about 3 %.

Scenes: **village** (start position), **forest** (26 s down the mud road), **rain** (same, in settled rain).

## 2560x1440, preset `high`, MSAA 4x, native resolution

| Scene | Before (wgpu 29) | `--rt off` | `--rt low` (hybrid) | `--rt high` (full) |
|---|---|---|---|---|
| Village | 44.0 fps (22.7 ms) | 47.2 fps (21.2 ms) | 36.2 fps (27.6 ms) | 20.3 fps (49.2 ms) |
| Forest | 38.8 fps (25.8 ms) | 40.7 fps (24.5 ms) | 31.9 fps (31.3 ms) | 12.5 fps (79.9 ms) |
| Rain | 36.0 fps (27.8 ms) | 37.7 fps (26.5 ms) | 30.1 fps (33.3 ms) | 12.2 fps (81.8 ms) |

`--rt off` is the old renderer. It came out 5-7 % faster than the "before" column, which was measured an hour
earlier on wgpu 29; whether that is the wgpu upgrade or the machine's state was not separated.
The `high` column was measured before two small shading fixes that do not touch its cost.

## This Mac's automatic settings (3600x2260 window, preset `medium`, 61 % render scale)

| Scene | `--rt off` | `--rt low` (default on this Mac) |
|---|---|---|
| Village | 60.1 fps (16.6 ms) | 44.4 fps (22.5 ms) |
| Forest | 52.8 fps (19.0 ms) | 39.7 fps (25.2 ms) |
| Rain | 48.3 fps (20.7 ms) | 37.1 fps (27.0 ms) |

Hybrid ray tracing costs 6-7 ms a frame here, about a quarter of the frame rate.

## Where the hybrid mode's time goes (village, 1440p)

| Configuration | Frame time | Difference |
|---|---|---|
| Ray tracing off | 20.9 ms | |
| On, but nothing traced (structures, accumulation, filters, lookup; SSAO removed) | 23.6 ms | +2.7 ms |
| On | 28.0 ms | +4.4 ms for the rays |
| On, top-level structure built once instead of every frame | 26.8 ms | -1.2 ms |

About 1.5 ms of CPU time per frame goes into the instance list and the top-level rebuild.

## The cost of a ray query in a forward shader (Apple GPU)

1280x720, village, with mirror rays compiled into every lit surface shader (the first implementation):

| Configuration | Frame time |
|---|---|
| Ray tracing off | 11.9 ms |
| Queries compiled in, executed for glossy pixels | 80 ms |
| Queries compiled in, never executed | 61 ms |
| Queries compiled in, never executed, screen pass skipped too | 54 ms |
| Queries only in the screen pass (what shipped), hybrid | 17.3 ms |

At 2560x1440 the first of these did not finish frames at all: the GPU dropped them, the image came out black
and the benchmark reported impossible frame times (4 ms).

## Not measured

- Frame-time percentiles, VRAM use, shader compilation time.
- Anything on Windows, on a discrete GPU, or at 3840x2160 / 7680x2160.
- GPU stage timing is implemented (`--gpu-prof`) but its numbers are not quoted: on this GPU the stages
  overlap in time and their sum exceeds the frame time.

## Correctness checks

- `--rt off` against the binary from before the upgrade, same camera, 2560x1440: mean absolute difference
  0.0000 of 255, largest single difference 1.
- Regression lap (6x6, differentials locked, 215 s on autopilot): identical final position, speed and damage
  with ray tracing off and on. Rendering does not feed back into the simulation.
- Windowed start on this Mac with default arguments: hybrid mode came on, 120 fps at 960x540 (vsync-limited),
  no errors in 8 seconds.

## Before / after

`docs/comparisons/`: eight scenes at 2560x1440, same camera, time of day and weather. Top = before,
bottom = hybrid ray tracing.

1. Forest in daylight 2. Forest in rain 3. Wet road with puddles 4. Truck in mud 5. Night with headlights
6. Ford 7. Truck close-up 8. Village

## After the second pass (new trees, scanned models)

This Mac's automatic settings (3600x2260 window, preset `medium`, 61 % render scale), ray tracing off:

| Scene | Before | After |
|---|---|---|
| Village | 60.1 fps (16.6 ms) | 54.0 fps (18.5 ms) |
| Forest | 52.8 fps (19.0 ms) | 43.9 fps (22.8 ms) |
| Rain | 48.3 fps (20.7 ms) | 39.6 fps (25.3 ms) |

The first version of the new trees ran the forest at 19.5 fps. What brought it back: far tree models of about
280 triangles instead of 1,100, mid models of about 2,000 instead of 7,600, the camera's draws sorted nearest
first, a single shadow tap for leaves, and coarser models in the shadow maps. Ferns and root plates cost
well under 1 ms together. Ray tracing on top of this was not re-measured.

## After the third pass (mirror pass, far grass, wildlife, rounder geometry)

Same settings (3600x2260 window, preset `medium`, 61 % render scale):

| Scene | Ray tracing off | Traced reflections (the default on this Mac) |
|---|---|---|
| Village | 50.4 fps (19.9 ms) | 46.8 fps (21.4 ms) |
| Forest | 42.7 fps (23.4 ms) | 39.5 fps (25.3 ms) |
| Rain | 40.9 fps (24.5 ms) | 37.7 fps (26.5 ms) |

Far grass, wildlife and the doubled sides of round shapes together cost about 1 fps against the second pass.
Traced reflections cost about 1.5-2 ms: roughly a third is gathering and rebuilding the scene for the rays
(every third frame), the rest was not traced further than "present even when no water is in view".
At the ford with the camera over the water: 35.3 fps off, 31.8 fps with reflections.

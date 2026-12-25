// ---------------------------------------------------------------------------
// Shared frame data (bind group 0) and helpers. Prepended to every scene shader.
// ---------------------------------------------------------------------------
struct Globals {
    view_proj: mat4x4f,
    inv_view_proj: mat4x4f,
    view: mat4x4f,
    cam_pos: vec4f,      // xyz, w = time (s)
    cam_fwd: vec4f,      // xyz, w = near plane
    sun_dir: vec4f,      // direction towards the sun, w = sun disc intensity
    sun_color: vec4f,    // radiance of direct sun light
    amb_sky: vec4f,      // zenith sky radiance
    amb_horizon: vec4f,  // horizon sky radiance
    amb_ground: vec4f,   // bounce light from the ground
    fog_color: vec4f,    // rgb, a = density at base height
    fog_params: vec4f,   // x = height falloff, y = base height, z = sun scattering strength, w = max march distance
    screen: vec4f,       // w, h, 1/w, 1/h
    wind: vec4f,         // dir.x, dir.z, strength, time
    cascade_vp: array<mat4x4f, 4>,
    cascade_far: vec4f,
    cascade_texel: vec4f,
    lamp_pos: array<vec4f, 2>,   // xyz, w = intensity
    lamp_dir: array<vec4f, 2>,   // xyz, w = cos(outer cone)
    misc: vec4f,         // x = exposure, y = brake light, z = frame index, w = reverse light
    veh_pos: vec4f,      // xyz of the vehicle, w = headlight emissive
    quality: vec4f,      // x = clip grid N, y = world size, z = shadow fade distance, w = cloudiness
    cascade_uv: vec4f,   // fraction of the shadow-map layer each cascade occupies
    weather: vec4f,      // x = rain intensity, y = ground wetness, z = puddle rise (m), w = overcast
    veh_wade: vec4f,     // x = chassis height of the wading tide mark, y = how wet it still is, z = which vehicle
    rt: vec4f,           // x = ray tracing (0 off, 1 on, 2 on with history), y = traced pixel of the cell, z = cell size, w = 1 bounce light, 2 + contact shadows
    debug: vec4f,        // x = debug view, y = frame counter for the ray tracing noise, z = 1 no reflection rays, w = 1 foliage shadows from the shadow maps
    prev_view_proj: mat4x4f,
    lamp_vp: mat4x4f,
    pl_info: vec4f,      // street lamps: x = how far lit (0 by day), y = grid cells per metre
    pl_pos: array<vec4f, 96>,    // xyz, w = reach
    pl_col: array<vec4f, 96>,    // rgb, w = strength (0 = out)
    pl_grid: array<vec4u, 512>,  // 32 x 32 cells, two to a vector: eight lamp numbers to a cell, a byte each, 255 = no more
};
struct Pass {
    view_proj: mat4x4f,
    cam_pos: vec4f,      // camera used for LOD / clipmap centre (always the main camera)
    params: vec4f,       // x = 1 for shadow pass
};

@group(0) @binding(0) var<uniform> G: Globals;
@group(0) @binding(1) var<uniform> P: Pass;
@group(0) @binding(2) var tex_albedo: texture_2d_array<f32>;
@group(0) @binding(3) var tex_normal: texture_2d_array<f32>;
@group(0) @binding(4) var samp_repeat: sampler;
@group(0) @binding(5) var samp_clamp: sampler;
@group(0) @binding(6) var height_tex: texture_2d<f32>;
@group(0) @binding(7) var deform_tex: texture_2d<f32>;
@group(0) @binding(8) var splat_tex: texture_2d<f32>;
@group(0) @binding(9) var aux_tex: texture_2d<f32>;
@group(0) @binding(10) var water_tex: texture_2d<f32>;
@group(0) @binding(11) var detail_tex: texture_2d<f32>;
@group(0) @binding(12) var ripple_tex: texture_2d<f32>;
@group(0) @binding(13) var lamp_tex: texture_2d<f32>;
@group(0) @binding(14) var screen_tex: texture_2d<f32>;

const WORLD: f32 = 400.0;
const HALF: f32 = 200.0;
const DEF_SCALE: f32 = 3.2767;
const HM_TEXEL: f32 = 0.390625;      // 400 / 1024
const DEF_TEXEL: f32 = 0.048828125;  // 400 / 8192
const PI: f32 = 3.14159265;

/// The street lamps that reach the cell of the ground `xz` lies in: eight numbers, a byte each, 255 ends the list.
fn lamp_cell(xz: vec2f) -> vec2u {
    let c = vec2i(floor((xz + HALF) * G.pl_info.y));
    if (c.x < 0 || c.y < 0 || c.x >= 32 || c.y >= 32) { return vec2u(0xffffffffu); }
    let ci = c.y * 32 + c.x;
    let g = G.pl_grid[ci >> 1];
    if ((ci & 1) == 1) { return g.zw; }
    return g.xy;
}
fn world_uv(xz: vec2f) -> vec2f {
    return xz / WORLD + 0.5;
}
fn base_height(xz: vec2f) -> f32 {
    return textureSampleLevel(height_tex, samp_clamp, world_uv(xz), 0.0).r;
}
fn deform_at(xz: vec2f, lod: f32) -> f32 {
    return textureSampleLevel(deform_tex, samp_clamp, world_uv(xz), lod).r * DEF_SCALE;
}
fn ground_height(xz: vec2f, lod: f32) -> f32 {
    return base_height(xz) + deform_at(xz, lod);
}

fn hash12(p: vec2f) -> f32 {
    var p3 = fract(vec3f(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}
fn hash22(p: vec2f) -> vec2f {
    var p3 = fract(vec3f(p.xyx) * vec3f(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.xx + p3.yz) * p3.zy);
}
fn hash13(p: vec3f) -> f32 {
    var p3 = fract(p * 0.1031);
    p3 += dot(p3, p3.zyx + 31.32);
    return fract((p3.x + p3.y) * p3.z);
}
fn vnoise(p: vec2f) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash12(i), hash12(i + vec2f(1.0, 0.0)), u.x), mix(hash12(i + vec2f(0.0, 1.0)), hash12(i + vec2f(1.0, 1.0)), u.x), u.y);
}
fn fbm(p: vec2f) -> f32 {
    var s = 0.0;
    var a = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        s += a * vnoise(q);
        q = q * 2.03 + vec2f(17.1, 9.2);
        a *= 0.5;
    }
    return s;
}
// Interleaved gradient noise (screen-space dither)
fn ign(p: vec2f) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2f(0.06711056, 0.00583715))));
}
fn saturate(x: f32) -> f32 {
    return clamp(x, 0.0, 1.0);
}
fn luma(c: vec3f) -> f32 {
    return dot(c, vec3f(0.2126, 0.7152, 0.0722));
}

// Interactive water waves around the vehicle: x = surface height offset (m), y = stirred-up silt.
fn ripple_sim(xz: vec2f) -> vec2f {
    let d = abs(xz - G.veh_pos.xz);
    let fade = 1.0 - smoothstep(12.0, 14.5, max(d.x, d.y));
    return textureSampleLevel(ripple_tex, samp_repeat, xz / 32.0, 0.0).rg * fade;
}

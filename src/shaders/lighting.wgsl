// ---------------------------------------------------------------------------
// Lighting (bind group 1): shadows, sky model, PBR, headlights.
// ---------------------------------------------------------------------------
@group(1) @binding(0) var shadow_tex: texture_depth_2d_array;
@group(1) @binding(1) var shadow_samp: sampler_comparison;
@group(1) @binding(2) var ssao_tex: texture_2d<f32>;
@group(1) @binding(3) var prev_tex: texture_2d<f32>;
@group(1) @binding(4) var lind_tex: texture_2d<f32>;

// Analytic sky radiance for a direction. Used for the sky dome, reflections and ambient.
fn sky_color(dir: vec3f) -> vec3f {
    let d = normalize(dir);
    let sun = G.sun_dir.xyz;
    let h = d.y;
    let cs = max(dot(d, sun), 0.0);
    // horizon -> zenith gradient
    let t = pow(saturate(h), 0.42);
    var col = mix(G.amb_horizon.rgb, G.amb_sky.rgb, t);
    // warm forward scattering glow around the sun, stronger near the horizon
    let glow = pow(cs, 6.0) * 0.35 + pow(cs, 48.0) * 0.9;
    col += G.sun_color.rgb * glow * 0.085 * (1.0 - 0.6 * t);
    // below the horizon: ground
    let g = G.amb_ground.rgb;
    let k = smoothstep(0.0, -0.12, h);
    col = mix(col, g, k);
    return col;
}

// Environment used for specular reflections: sky plus a dark forest band at the horizon.
fn env_color(dir: vec3f, rough: f32) -> vec3f {
    let d = normalize(dir);
    var col = sky_color(d);
    let band_h = 0.16 + 0.05 * sin(atan2(d.z, d.x) * 9.0) + 0.04 * sin(atan2(d.z, d.x) * 23.0 + 1.3);
    let forest = smoothstep(band_h + 0.05 + rough * 0.3, band_h - 0.03 - rough * 0.2, d.y) * smoothstep(-0.35, -0.02, d.y + rough * 0.2);
    let forest_col = G.amb_ground.rgb * vec3f(0.55, 0.75, 0.5);
    col = mix(col, forest_col, forest * 0.92);
    // blur towards the average for rough surfaces
    let avg = mix(G.amb_ground.rgb, (G.amb_sky.rgb + G.amb_horizon.rgb) * 0.5, saturate(d.y * 0.5 + 0.5));
    return mix(col, avg, saturate(rough * rough * 1.6));
}

// Diffuse irradiance from the sky hemisphere for a normal.
fn ambient_irradiance(n: vec3f) -> vec3f {
    let up = n.y * 0.5 + 0.5;
    let sky = mix(G.amb_horizon.rgb, G.amb_sky.rgb, 0.6) * 1.9;
    var c = mix(G.amb_ground.rgb, sky, up);
    // slight directional tint from the sun side of the sky
    c += G.sun_color.rgb * 0.012 * saturate(dot(n, normalize(vec3f(G.sun_dir.x, 0.25, G.sun_dir.z))));
    // partial white balance: pure sky light would turn every shaded surface blue-grey
    c = mix(c, vec3f(luma(c)) * vec3f(1.04, 1.0, 0.93), 0.5);
    return c;
}

// how far behind the nearest caster a cascade's depth range begins (must match Views::new)
const SHADOW_BACK: f32 = 260.0;

fn shadow_cascade(wp: vec3f, n: vec3f, c: i32) -> f32 {
    let texel = G.cascade_texel[c];
    let ndl = saturate(dot(n, G.sun_dir.xyz));
    let offs = n * texel * (1.2 + 2.2 * (1.0 - ndl));
    let sp = G.cascade_vp[c] * vec4f(wp + offs, 1.0);
    let uv = sp.xy * vec2f(0.5, -0.5) + 0.5;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || sp.z > 1.0) {
        return 1.0;
    }
    let dims = vec2f(textureDimensions(shadow_tex));
    let ts = 1.0 / dims;
    let sc = G.cascade_uv[c];
    let uvs = uv * sc;
    let lim = vec2f(sc) - ts * 1.5;
    var s = 0.0;
    // how far above this point is whatever shades it? a shadow is sharp at the foot of a post and
    // soft where the top of a tree falls across the road
    var k = 1.1;
    var rot = vec2f(1.0, 0.0);
    if (c <= 1) {
        let pc = vec2i(uvs * dims);
        let top = vec2i(lim * dims);
        var zb = 0.0;
        var nb = 0.0;
        for (var i = 0; i < 5; i++) {
            let o = array<vec2i, 5>(vec2i(0, 0), vec2i(3, 1), vec2i(-1, 3), vec2i(-3, -1), vec2i(1, -3))[i];
            let d = textureLoad(shadow_tex, clamp(pc + o, vec2i(0), top), c, 0);
            if (d < sp.z - 0.0008) { zb += d; nb += 1.0; }
        }
        if (nb > 0.0) {
            // depth difference -> metres -> width of the penumbra in texels (the sun taken a little larger than life)
            let range = texel * dims.x * sc + SHADOW_BACK;
            k = clamp(0.9 + (sp.z - zb / nb) * range * 0.034 / texel, 0.9, 4.2);
        }
        if (k > 1.6) {
            // a wide kernel is turned by a different angle at every pixel, so its nine taps do not show as steps
            let a = hash12(wp.xz * 91.7 + wp.yy * 53.1) * 6.283;
            rot = vec2f(cos(a), sin(a));
        }
    }
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2f(f32(x), f32(y));
            let q = vec2f(o.x * rot.x - o.y * rot.y, o.x * rot.y + o.y * rot.x);
            s += textureSampleCompareLevel(shadow_tex, shadow_samp, min(uvs + q * ts * k, lim), c, sp.z - 0.00035);
        }
    }
    return s / 9.0;
}

// Sun visibility with cascade selection and blending. `vdist` = view distance.
fn sun_shadow(wp: vec3f, n: vec3f, vdist: f32) -> f32 {
    var c = 3;
    if (vdist < G.cascade_far.x) { c = 0; }
    else if (vdist < G.cascade_far.y) { c = 1; }
    else if (vdist < G.cascade_far.z) { c = 2; }
    if (vdist > G.cascade_far.w) {
        return 1.0;
    }
    var s = shadow_cascade(wp, n, c);
    let far_c = G.cascade_far[c];
    let band = far_c * 0.12;
    if (c < 3 && vdist > far_c - band) {
        let s2 = shadow_cascade(wp, n, c + 1);
        s = mix(s, s2, (vdist - (far_c - band)) / band);
    }
    let fade = smoothstep(G.cascade_far.w * 0.85, G.cascade_far.w, vdist);
    return mix(s, 1.0, fade);
}

// Cheap single-tap shadow lookup for volumetrics.
fn sun_shadow_fast(wp: vec3f, vdist: f32) -> f32 {
    var c = 3;
    if (vdist < G.cascade_far.x) { c = 0; }
    else if (vdist < G.cascade_far.y) { c = 1; }
    else if (vdist < G.cascade_far.z) { c = 2; }
    let sp = G.cascade_vp[c] * vec4f(wp, 1.0);
    let uv = sp.xy * vec2f(0.5, -0.5) + 0.5;
    if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0 || sp.z > 1.0) {
        return 1.0;
    }
    return textureSampleCompareLevel(shadow_tex, shadow_samp, uv * G.cascade_uv[c], c, sp.z - 0.0006);
}

fn d_ggx(ndh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = ndh * ndh * (a2 - 1.0) + 1.0;
    return a2 / (PI * d * d + 1e-7);
}
fn v_smith(ndv: f32, ndl: f32, a: f32) -> f32 {
    let k = a * 0.5 + 0.0001;
    let gv = ndv / (ndv * (1.0 - k) + k);
    let gl = ndl / (ndl * (1.0 - k) + k);
    return gv * gl / (4.0 * ndv * ndl + 1e-4);
}
fn f_schlick(f0: vec3f, vdh: f32) -> vec3f {
    let f = pow(saturate(1.0 - vdh), 5.0);
    return f0 + (vec3f(1.0) - f0) * f;
}

struct Surf {
    albedo: vec3f,
    n: vec3f,
    rough: f32,
    metal: f32,
    ao: f32,          // ambient occlusion (0..1)
    sky_vis: f32,     // large-scale sky visibility (forest canopy)
    translucency: f32,
    clearcoat: f32,
};

fn direct_brdf(s: Surf, v: vec3f, l: vec3f, radiance: vec3f) -> vec3f {
    let n = s.n;
    let ndl_raw = dot(n, l);
    let ndl = saturate(ndl_raw);
    // (seen edge-on, the visibility term of a rough surface runs away: a leaf card at a grazing angle
    // would flash white for a frame)
    let ndv = max(dot(n, v), 0.08);
    let h = normalize(v + l);
    let ndh = saturate(dot(n, h));
    let vdh = saturate(dot(v, h));
    let f0 = mix(vec3f(0.04), s.albedo, s.metal);
    let a = max(s.rough * s.rough, 0.003);
    // grazing-angle Fresnel is damped on rough surfaces and thin foliage
    let fmax = max(vec3f(1.0 - s.rough), f0);
    let fr = f0 + (fmax - f0) * pow(saturate(1.0 - vdh), 5.0);
    var spec = fr * (d_ggx(ndh, a) * v_smith(ndv, max(ndl, 0.02), a)) * (1.0 - 0.7 * s.translucency);
    // a leaf glints, it does not dazzle
    spec = min(spec, vec3f(mix(1e4, 0.045, s.translucency)));
    let diff = s.albedo * (1.0 - s.metal) / PI;
    var col = (diff + spec) * radiance * ndl;
    if (s.clearcoat > 0.0) {
        let ac = 0.045;
        let fc = (0.04 + 0.96 * pow(saturate(1.0 - vdh), 5.0)) * s.clearcoat;
        col = col * (1.0 - fc) + radiance * ndl * fc * d_ggx(ndh, ac) * v_smith(ndv, ndl, 0.2);
    }
    if (s.translucency > 0.0) {
        // light passing through thin leaves
        let back = saturate(-ndl_raw) * 0.6 + pow(saturate(dot(-v, l)), 4.0) * 0.5;
        col += s.albedo * vec3f(1.0, 1.12, 0.6) * radiance * back * s.translucency / PI * 0.8;
    }
    return col;
}

// What the headlamps reach: their own shadow map (layer 4), seen from between the two lamps.
// `taps` = 1 for the mist, 4 for surfaces.
fn lamp_shadow(wp: vec3f, taps: i32) -> f32 {
    let sp = G.lamp_vp * vec4f(wp, 1.0);
    if (sp.w < 1.35) { return 1.0; }
    let q = sp.xyz / sp.w;
    let uv = q.xy * vec2f(0.5, -0.5) + 0.5;
    if (uv.x < 0.002 || uv.x > 0.998 || uv.y < 0.002 || uv.y > 0.998 || q.z > 1.0) { return 1.0; }
    // a fixed distance of bias, converted to this depth's scale (far * near / (far - near) = 1.32)
    let ref_z = q.z - (0.06 + 0.014 * sp.w) * 1.32 / (sp.w * sp.w);
    if (taps == 1) {
        return textureSampleCompareLevel(shadow_tex, shadow_samp, uv, 4, ref_z);
    }
    let ts = 0.75 / vec2f(textureDimensions(shadow_tex));
    var sh = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = vec2f(f32(i & 1) * 2.0 - 1.0, f32(i >> 1) * 2.0 - 1.0);
        sh += textureSampleCompareLevel(shadow_tex, shadow_samp, uv + o * ts, 4, ref_z);
    }
    return sh * 0.25;
}

fn headlights(s: Surf, wp: vec3f, v: vec3f) -> vec3f {
    var col = vec3f(0.0);
    if (G.lamp_pos[0].w + G.lamp_pos[1].w <= 0.0) { return col; }
    // leaves let some of the beam through
    let lsh = mix(lamp_shadow(wp + s.n * 0.04, 4), 1.0, 0.25 * s.translucency);
    if (lsh <= 0.0) { return col; }
    for (var i = 0; i < 2; i++) {
        let inten = G.lamp_pos[i].w;
        if (inten <= 0.0) { continue; }
        let d = wp - G.lamp_pos[i].xyz;
        let dist2 = dot(d, d);
        let dist = sqrt(dist2);
        let l = -d / dist;
        let cone = dot(-l, G.lamp_dir[i].xyz);
        let co = G.lamp_dir[i].w;
        let spot = smoothstep(co, mix(co, 1.0, 0.55), cone);
        if (spot <= 0.0) { continue; }
        let hot = 1.0 + 2.0 * smoothstep(0.93, 0.995, cone);
        let atten = inten * spot * hot / (1.0 + dist2 * 0.06) * smoothstep(75.0, 30.0, dist);
        let ss = Surf(s.albedo, s.n, s.rough, s.metal, 1.0, 1.0, s.translucency * 0.5, 0.0);
        col += direct_brdf(ss, v, l, vec3f(1.0, 0.86, 0.62) * atten * lsh);
    }
    return col;
}

// Screen-space reflection for glossy opaque surfaces: march the mirror ray against this frame's depth
// and take the colour from last frame's image. rgb = reflected radiance, a = confidence.
fn ssr(wp: vec3f, r: vec3f, frag_xy: vec2f) -> vec4f {
    var tprev = 0.0;
    // (white noise here: the interleaved kind draws diagonal hatching across a car's paint)
    var t = 0.18 + 0.22 * hash12(frag_xy + 3.7);
    for (var i = 0; i < 11; i++) {
        let p = wp + r * t;
        let clip = G.view_proj * vec4f(p, 1.0);
        if (clip.w <= 0.0) { break; }
        let uv = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
        if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) { break; }
        let pz = dot(p - G.cam_pos.xyz, G.cam_fwd.xyz);
        let sz = textureSampleLevel(lind_tex, samp_clamp, uv, 0.0).r;
        if (pz > sz + 0.04) {
            // behind something: a hit if that something is not much nearer than the ray
            if (pz - sz > 0.8 + t * 0.4) { break; }
            var a = tprev;
            var b = t;
            var best = uv;
            for (var j = 0; j < 4; j++) {
                let m = (a + b) * 0.5;
                let pm = wp + r * m;
                let cm = G.view_proj * vec4f(pm, 1.0);
                let um = cm.xy / cm.w * vec2f(0.5, -0.5) + 0.5;
                let zm = dot(pm - G.cam_pos.xyz, G.cam_fwd.xyz);
                if (zm > textureSampleLevel(lind_tex, samp_clamp, um, 0.0).r) { b = m; best = um; } else { a = m; }
            }
            let e = smoothstep(0.0, 0.07, best.x) * smoothstep(1.0, 0.93, best.x) * smoothstep(0.0, 0.07, best.y) * smoothstep(1.0, 0.93, best.y);
            return vec4f(textureSampleLevel(prev_tex, samp_clamp, best, 0.0).rgb, e);
        }
        tprev = t;
        t = t * 1.42 + 0.16;
    }
    return vec4f(0.0);
}

// The last half metre of shadow: a short march towards the sun through this frame's depth. It catches
// what the shadow maps are too coarse for: a stone on the road, a bolt head, the foot of a fence post.
fn sun_contact(wp: vec3f, n: vec3f, frag_xy: vec2f, vdist: f32) -> f32 {
    let l = G.sun_dir.xyz;
    let len = 0.07 + vdist * 0.028;
    let dims = vec2f(textureDimensions(lind_tex));
    let j = ign(frag_xy);
    let start = wp + n * (0.012 + vdist * 0.0022);
    for (var i = 0; i < 7; i++) {
        let t = len * (f32(i) + 0.3 + j) / 7.0;
        let p = start + l * t;
        let clip = G.view_proj * vec4f(p, 1.0);
        if (clip.w <= 0.0) { break; }
        let uv = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
        if (uv.x < 0.0 || uv.x >= 1.0 || uv.y < 0.0 || uv.y >= 1.0) { break; }
        let pz = dot(p - G.cam_pos.xyz, G.cam_fwd.xyz);
        let sz = textureLoad(lind_tex, vec2i(uv * dims), 0).r;
        let d = pz - sz;
        if (d > 0.012 + pz * 0.002 && d < 0.18 + t * 1.5) {
            return 1.0 - 0.85 * (1.0 - smoothstep(22.0, 34.0, vdist));
        }
    }
    return 1.0;
}

// Full shading of an opaque surface point.
// ---- street lamps
// Three ways of lighting, each where it is worth its cost. Near the camera every lamp that reaches the point is
// worked out in full (found through a grid over the world, so the number of lamps in the world does not matter),
// with its gleam on wet and polished things. Far off the same light comes ready-made from a map of the ground,
// baked when the world is built: one look-up, however many lamps. The map also holds the shadows that buildings
// and fences throw in lamplight, which the near lamps borrow. The vehicle, which moves, throws its own.

/// 1 where the surface being shaded belongs to the vehicle (it does not shadow itself from the lamps).
var<private> lamp_self: f32 = 0.0;

/// The shadow of the vehicle in the light of a lamp: a march towards the lamp past the box of its body.
fn veh_lamp_shadow(wp: vec3f, l: vec3f, dist: f32) -> f32 {
    let rel = wp - (G.veh_pos.xyz + vec3f(0.0, 0.25, 0.0));
    if (dot(rel, rel) > 400.0 || lamp_self > 0.5) { return 1.0; }
    // (most rays to a lamp pass nowhere near the vehicle: those are let through at once)
    let tc = -dot(rel, l);
    let miss = rel + l * max(tc, 0.0);
    if (tc < -3.6 || dot(miss, miss) > 13.0) { return 1.0; }
    let f = normalize(G.lamp_dir[0].xz + vec2f(1e-5));
    let van = step(0.5, G.veh_wade.z);
    let half = vec3f(mix(3.15, 2.2, van), 0.95, mix(1.1, 0.95, van));
    let off = mix(-0.35, 0.0, van);
    var sh = 1.0;
    var t = 0.25;
    for (var i = 0; i < 7; i++) {
        let p = rel + l * t;
        let q = abs(vec3f(dot(p.xz, f) - off, p.y, dot(p.xz, vec2f(-f.y, f.x)))) - half;
        let sd = length(max(q, vec3f(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0);
        sh = min(sh, saturate(sd * 5.0 / t + 0.5 * sd));
        t += max(sd, 0.25);
        if (t > dist || sh <= 0.0) { break; }
    }
    return sh;
}

fn street_lamps(s: Surf, wp: vec3f, v: vec3f) -> vec3f {
    let dusk = G.pl_info.x;
    if (dusk <= 0.0) { return vec3f(0.0); }
    let ids = lamp_cell(wp.xz);
    if ((ids.x & 255u) == 255u) { return vec3f(0.0); }
    // (a wall is looked up a step out from its face, so that it does not stand in its own shadow)
    let baked = textureSampleLevel(lamp_tex, samp_clamp, world_uv(wp.xz + s.n.xz * 0.6), 0.0);
    let far = smoothstep(60.0, 95.0, distance(wp, G.cam_pos.xyz));
    var col = vec3f(0.0);
    if (far > 0.0) {
        // the map holds the light falling on level ground; what stands upright takes rather less of it,
        // and what is above the lamps none
        let e = baked.rgb * baked.rgb * 8.0;
        let hgt = wp.y - base_height(wp.xz);
        let k = mix(0.5, 1.0, saturate(s.n.y)) * (1.0 - smoothstep(5.0, 9.0, hgt));
        col += s.albedo * (1.0 - s.metal) * e * (k * dusk * far / PI);
    }
    if (far < 1.0) {
        var acc = vec3f(0.0);
        let ss = Surf(s.albedo, s.n, s.rough, s.metal, 1.0, 1.0, s.translucency * 0.5, 0.0);
        // (what is rough and dull throws no highlight worth working out: brick, plaster, dry ground take the
        // light as plain matt surfaces; wet asphalt, paint, glass and metal get the whole of it)
        let plain = s.rough > 0.72 && s.metal < 0.5 && s.translucency <= 0.0;
        for (var i = 0u; i < 8u; i++) {
            let word = select(ids.x, ids.y, i >= 4u);
            let id = (word >> ((i & 3u) * 8u)) & 255u;
            if (id == 255u) { break; }
            let c = G.pl_col[id];
            if (c.w <= 0.0) { continue; }
            let d = G.pl_pos[id].xyz - wp;
            let d2 = dot(d, d);
            let rr = G.pl_pos[id].w * G.pl_pos[id].w;
            if (d2 > rr) { continue; }
            let fall = 1.0 - d2 / rr;
            let inv = inverseSqrt(max(d2, 1e-4));
            let l = d * inv;
            // (a wide pool: the light of a lamp on a mast reaches the far kerb and the foot of the next lamp)
            var power = c.w * dusk * fall * fall / (1.0 + d2 * 0.045);
            // (the faint outer edge of a pool is not worth a highlight)
            if (power < 0.012) { continue; }
            power *= veh_lamp_shadow(wp, l, d2 * inv);
            if (plain) {
                acc += c.rgb * (power * saturate(dot(s.n, l)));
            } else {
                acc += direct_brdf(ss, v, l, c.rgb * power);
            }
        }
        if (plain) { acc *= s.albedo / PI; }
        col += acc * (baked.a * (1.0 - far));
    }
    return col;
}

fn shade(s_in: Surf, wp: vec3f, frag_xy: vec2f) -> vec3f {
    // where the normal changes faster than the pixels can follow (leaf noise, fine normal maps, thin
    // edges) the highlight is spread out instead of landing whole on one pixel in one frame
    var s = s_in;
    let nx = dpdx(s_in.n);
    let ny = dpdy(s_in.n);
    let a2 = s_in.rough * s_in.rough;
    s.rough = sqrt(sqrt(saturate(a2 * a2 + min(0.5 * (dot(nx, nx) + dot(ny, ny)), 0.18))));
    let to_cam = G.cam_pos.xyz - wp;
    let vdist = length(to_cam);
    let v = to_cam / vdist;
    // with hardware ray tracing the screen pass has already found this pixel's sun visibility and bounce light
    var rt = vec4f(0.0, 0.0, 0.0, -1.0);
    if (RT_ON && G.rt.x > 0.5) {
        rt = rt_fetch(frag_xy, dot(-to_cam, G.cam_fwd.xyz));
    }
    let traced = rt.a >= 0.0;
    var sh: f32;
    var sun_vis: f32;
    if (traced) {
        sh = rt.a;
        if (G.debug.w > 0.5) {
            // hybrid: the ray saw solid things only; the canopy's shadow comes from the shadow maps
            sh = min(sh, sun_shadow(wp, s.n, vdist));
        }
        // light scatters through thin foliage: never fully black in the crown
        sun_vis = mix(sh, max(sh, 0.3), s.translucency);
    } else {
        if (s.translucency > 0.5) {
            // leaves: one filtered tap is enough, the leaf pattern hides the rest
            sh = sun_shadow_fast(wp + s.n * 0.12, vdist);
            sh = mix(sh, 1.0, smoothstep(G.cascade_far.w * 0.85, G.cascade_far.w, vdist));
        } else {
            sh = sun_shadow(wp, s.n, vdist);
            if (sh > 0.03 && vdist < 34.0 && dot(s.n, G.sun_dir.xyz) > 0.0 && G.sun_dir.w > 0.05) {
                sh *= sun_contact(wp, s.n, frag_xy, vdist);
            }
        }
        // far from the camera fall back on canopy visibility as a shadow term
        let far_k = smoothstep(G.cascade_far.w * 0.7, G.cascade_far.w, vdist);
        let sh_f = mix(sh, max(sh, 0.38), s.translucency);
        sun_vis = sh_f * mix(1.0, mix(0.35, 1.0, s.sky_vis), far_k);
    }
    let direct = direct_brdf(s, v, G.sun_dir.xyz, G.sun_color.rgb * sun_vis);
    var col = direct;

    let f0 = mix(vec3f(0.04), s.albedo, s.metal);
    let ndv = max(dot(s.n, v), 1e-3);
    let fres = f0 + (max(vec3f(1.0 - s.rough), f0) - f0) * pow(saturate(1.0 - ndv), 5.0);
    var diff: vec3f;
    var so: f32;
    var ao: f32;
    var vis: f32;
    let bounce = traced && G.rt.w > 0.5;
    if (bounce) {
        // traced: what actually reaches the surface from the sky and from everything around it
        ao = s.ao;
        vis = 1.0;
        // a crown is porous: the bounce ray, which takes leaf cards for sheets, sees it far too closed
        let amb_rt = mix(rt.rgb, max(rt.rgb, ambient_irradiance(s.n) * mix(0.62, 1.0, s.sky_vis)), 0.6 * s.translucency);
        diff = s.albedo * (1.0 - s.metal) * amb_rt * ao;
        let open = ambient_irradiance(s.n);
        let seen = saturate(luma(rt.rgb) / max(luma(open), 1e-4));
        // a mirror looks one way, not over the hemisphere: shade under the trees dims a wet sheen only in part
        so = saturate(0.45 + 0.6 * seen + (1.0 - s.rough) * 0.12) * ao;
    } else {
        let ssao = textureSampleLevel(ssao_tex, samp_clamp, frag_xy * G.screen.zw, 0.0).r;
        ao = s.ao * ssao;
        vis = mix(0.62, 1.0, s.sky_vis);
        // under the canopy the sky light is filtered by leaves: warmer, greener, less blue
        let canopy = 1.0 - s.sky_vis;
        let amb_tint = mix(vec3f(1.0), vec3f(1.0, 0.96, 0.6), canopy * 0.85);
        diff = s.albedo * (1.0 - s.metal) * ambient_irradiance(s.n) * vis * ao * amb_tint;
        diff += s.albedo * (1.0 - s.metal) * G.sun_color.rgb * vec3f(0.020, 0.024, 0.009) * canopy * ao;
        // specular occlusion: horizon + ao
        so = saturate(ao + (1.0 - s.rough) * 0.25) * mix(0.4, 1.0, s.sky_vis);
    }
    let r = reflect(-v, s.n);
    var env = env_color(r, s.rough);
    // glossy things mirror what is actually around them
    var hit = vec4f(0.0);
    let glossy = s.rough < 0.38 || s.clearcoat > 0.3;
    if (glossy && vdist < 38.0) {
        hit = ssr(wp + s.n * 0.03, r, frag_xy);
        hit.a *= 1.0 - smoothstep(26.0, 38.0, vdist);
    }
    if (s.metal > 0.5 && s.rough < 0.11) {
        // a true mirror: whatever the screen does not show was found by a ray in the mirror pass
        let m = rt_mirror(frag_xy);
        hit = vec4f(mix(m.rgb, hit.rgb, hit.a), max(hit.a, m.a));
    }
    env = mix(env, hit.rgb, hit.a * (1.0 - smoothstep(0.2, 0.38, s.rough)));
    var spec = env * fres * mix(so, 1.0, hit.a * 0.6) * (1.0 - 0.8 * s.translucency);
    if (s.clearcoat > 0.0) {
        let fc = (0.04 + 0.96 * pow(saturate(1.0 - ndv), 5.0)) * s.clearcoat;
        let coat = mix(env_color(r, 0.03) * mix(0.35, 1.0, s.sky_vis), hit.rgb, hit.a);
        spec = spec * (1.0 - fc) + coat * fc;
    }
    col += diff * (vec3f(1.0) - fres) + spec;
    if (s.translucency > 0.0) {
        if (bounce) {
            col += s.albedo * rt.rgb * 0.3 * s.translucency;
        } else {
            col += s.albedo * ambient_irradiance(-s.n) * vis * ao * 0.35 * s.translucency;
        }
    }
    col += headlights(s, wp, v);
    col += street_lamps(s, wp, v);
    // nothing that is not a number may reach the picture: one such pixel is a white flash, and the
    // bloom spreads it into a halo
    if (!(col.x >= 0.0 && col.y >= 0.0 && col.z >= 0.0)) { col = vec3f(0.0); }
    col = min(col, vec3f(4000.0));
    // ---- debug views: one ingredient of the shading at a time (scaled so that 1.0 comes out near white)
    let dv = i32(G.debug.x);
    if (dv > 0) {
        var d = vec3f(0.0);
        switch dv {
            case 1 { d = s.albedo; }
            case 2 { d = s.n * 0.5 + 0.5; }
            case 3 { d = vec3f(s.rough); }
            case 4 { d = vec3f(s.metal); }
            case 5 { d = vec3f(sun_vis); }
            case 6 { d = diff / max(s.albedo, vec3f(0.02)) * G.misc.x * 1.5; }
            case 7 { d = spec * G.misc.x * 1.5; }
            case 8 { d = vec3f(select(ao, saturate(luma(rt.rgb) / max(luma(ambient_irradiance(s.n)), 1e-4)), bounce)); }
            default { d = vec3f(-1.0); }
        }
        if (d.x >= 0.0) {
            // undo exposure so that the tone mapper returns roughly the value itself
            return d * 0.55 / max(G.misc.x, 1e-3);
        }
    }
    return col;
}

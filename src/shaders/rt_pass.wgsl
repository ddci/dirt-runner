// Ray-traced screen pass: one sun ray and one bounce ray per traced pixel, accumulated over time and
// cleaned up by a small edge-aware filter. Output: rgb = indirect diffuse light, a = sun visibility.
@group(2) @binding(0) var t0: texture_2d<f32>;
@group(2) @binding(1) var t1: texture_2d<f32>;
@group(2) @binding(2) var t2: texture_2d<f32>;
@group(2) @binding(3) var t3: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VOut {
    var o: VOut;
    let p = vec2f(f32((vi << 1u) & 2u), f32(vi & 2u));
    o.pos = vec4f(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = vec2f(p.x, 1.0 - p.y);
    return o;
}

fn view_ray(uv: vec2f) -> vec3f {
    let ndc = vec2f(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let wp4 = G.inv_view_proj * vec4f(ndc, 1.0, 1.0);
    return normalize(wp4.xyz / wp4.w - G.cam_pos.xyz);
}

// camera-relative position of a pixel (xyz) and its view depth (w); `d` = linear depth texture
fn pix_pos(d: texture_2d<f32>, px: vec2i, dims: vec2i) -> vec4f {
    let c = clamp(px, vec2i(0), dims - 1);
    let z = textureLoad(d, c, 0).r;
    let dir = view_ray((vec2f(c) + 0.5) / vec2f(dims));
    return vec4f(dir * (min(z, 5000.0) / max(dot(dir, G.cam_fwd.xyz), 1e-3)), z);
}

// two well-distributed numbers per pixel that change every frame
fn rnd2(px: vec2i, salt: f32) -> vec2f {
    let f = G.debug.y;
    let a = ign(vec2f(px) + vec2f(salt * 17.3, salt * 5.1));
    let b = ign(vec2f(px.yx) + vec2f(31.7 + salt * 29.1, 11.3));
    return fract(vec2f(a + f * 0.61803399, b + f * 0.75487766));
}

// Short march through the depth buffer towards the sun: the fine shadows the traced scene has no geometry
// for (ruts, grass, pebbles, the last centimetres under a tyre).
fn contact_shadow(d: texture_2d<f32>, dims: vec2i, p: vec3f, l: vec3f, z: f32, jitter: f32) -> f32 {
    let len = clamp(0.05 + z * 0.02, 0.07, 0.5);
    var occ = 0.0;
    for (var i = 0; i < 8; i++) {
        let q = p + l * (len * (f32(i) + jitter) / 8.0);
        let clip = G.view_proj * vec4f(G.cam_pos.xyz + q, 1.0);
        if (clip.w <= 0.0) { break; }
        let uv = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
        if (uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) { break; }
        let sz = textureLoad(d, clamp(vec2i(uv * vec2f(dims)), vec2i(0), dims - 1), 0).r;
        let qz = dot(q, G.cam_fwd.xyz);
        let behind = qz - sz;
        // something a little nearer than the ray, but not a whole object in the foreground
        if (behind > 0.004 + z * 0.0012 && behind < 0.06 + z * 0.012) {
            occ = 1.0;
            break;
        }
    }
    return 1.0 - occ * 0.8;
}

@fragment
fn fs_rt_trace(in: VOut) -> @location(0) vec4f {
    let dims = vec2i(textureDimensions(t0));
    // The traced buffers are `cell` times smaller than the screen. Each of their pixels stands for a cell of
    // screen pixels and looks at a different one of them every frame, so that over time it sees them all.
    let cell = max(i32(G.rt.z), 1);
    let ph = i32(G.rt.y);
    let px = vec2i(in.pos.xy) * cell + vec2i(ph % cell, ph / cell);
    if (px.x >= dims.x || px.y >= dims.y) {
        return vec4f(0.0, 0.0, 0.0, -1.0);
    }
    let P = pix_pos(t0, px, dims);
    let z = P.w;
    if (z > 900.0) {
        return vec4f(0.0, 0.0, 0.0, 1.0);
    }
    let p = P.xyz;
    // surface normal from the smaller depth difference each way
    let pr = pix_pos(t0, px + vec2i(1, 0), dims).xyz - p;
    let pl = p - pix_pos(t0, px - vec2i(1, 0), dims).xyz;
    let pu = pix_pos(t0, px + vec2i(0, 1), dims).xyz - p;
    let pd = p - pix_pos(t0, px - vec2i(0, 1), dims).xyz;
    var dx = pr;
    if (abs(dot(pl, G.cam_fwd.xyz)) < abs(dot(pr, G.cam_fwd.xyz))) { dx = pl; }
    var dy = pu;
    if (abs(dot(pd, G.cam_fwd.xyz)) < abs(dot(pu, G.cam_fwd.xyz))) { dy = pd; }
    var n = normalize(cross(dy, dx));
    if (dot(n, p) > 0.0) { n = -n; }
    let wp = G.cam_pos.xyz + p;
    let bias = 0.012 + z * 0.0016;

    // ---- the sun: a ray to a random point of its disc gives a penumbra that widens with distance
    var vis = 1.0;
    let sun = G.sun_dir.xyz;
    if (G.sun_color.r + G.sun_color.g + G.sun_color.b > 1e-3 && sun.y > -0.02) {
        let u = rnd2(px, 0.0);
        let t1v = normalize(cross(sun, vec3f(0.0, 1.0, 0.03)));
        let t2v = cross(sun, t1v);
        let r = sqrt(u.x) * 0.014;
        let a = u.y * 6.2832;
        let l = normalize(sun + (t1v * cos(a) + t2v * sin(a)) * r);
        // nothing in this world stands more than some forty metres above what it shades
        let reach = clamp(42.0 / max(l.y, 0.08), 70.0, 400.0);
        if (G.debug.w > 0.5) {
            // hybrid: leaves keep their shadow-map shadows and only solid things are traced. Where the
            // shadow map already says "dark" the ray could not change the answer, so it is not cast.
            if (z > G.cascade_far.w * 0.8 || sun_shadow_fast(wp + n * (bias * 3.0), z) > 0.02) {
                vis = rt_visible(wp + n * bias + l * bias, l, reach, 1u);
            }
        } else {
            vis = rt_visible(wp + n * bias + l * bias, l, reach, 3u);
        }
        // contact shadows only on the ground itself (ruts, pebbles, under tyres): in grass and crowns a
        // march through the depth buffer mistakes every neighbouring leaf for an occluder
        if (vis > 0.0 && G.rt.w > 1.5 && z < 60.0 && wp.y - ground_height(wp.xz, 0.0) < 0.1) {
            vis *= contact_shadow(t0, dims, p + n * (bias * 0.5), l, z, u.x);
        }
    }

    // ---- one diffuse bounce: what the surface sees in a cosine-weighted random direction
    var gi = vec3f(0.0);
    if (G.rt.w > 0.5) {
        let u = rnd2(px, 1.0);
        let cz = 1.0 - 2.0 * u.x;
        let sr = sqrt(max(1.0 - cz * cz, 0.0));
        let a = u.y * 6.2832;
        // depth-derived normals are rough on grass and leaves: lean them towards the sky a little
        let ng = normalize(n + vec3f(0.0, 0.7, 0.0));
        let d = normalize(ng + vec3f(sr * cos(a), cz, sr * sin(a)) * 0.999);
        gi = rt_radiance(wp + n * (bias * 2.0), d, 80.0, ambient_irradiance(d), false).rgb;
        // one stray bright sample must not sparkle for a second
        gi = min(gi, vec3f(6.0) * max(luma(G.amb_sky.rgb), 0.02) + G.sun_color.rgb * 0.5);
    }
    return vec4f(gi, vis);
}

struct TOut {
    @location(0) acc: vec4f,
    @location(1) depth: vec4f,
};

// the screen pixel a pixel of the traced buffers looks at this frame
fn traced_px(q: vec2i) -> vec2i {
    let cell = max(i32(G.rt.z), 1);
    let ph = i32(G.rt.y);
    return q * cell + vec2i(ph % cell, ph / cell);
}

// t0 = this frame's samples, t1 = history, t2 = linear depth (screen), t3 = depth the history was made with
@fragment
fn fs_rt_temporal(in: VOut) -> TOut {
    let sdims = vec2i(textureDimensions(t2));
    let dims = vec2i(textureDimensions(t0));
    let q = vec2i(in.pos.xy);
    let px = min(traced_px(q), sdims - 1);
    let z = textureLoad(t2, px, 0).r;
    var o: TOut;
    o.depth = vec4f(z, 0.0, 0.0, 1.0);
    if (z > 900.0) {
        o.acc = vec4f(0.0, 0.0, 0.0, 1.0);
        return o;
    }
    let fresh = textureLoad(t0, q, 0);
    // where was this point of the world on screen last frame?
    let dir = view_ray((vec2f(px) + 0.5) / vec2f(sdims));
    let wp = G.cam_pos.xyz + dir * (z / max(dot(dir, G.cam_fwd.xyz), 1e-3));
    let pc = G.prev_view_proj * vec4f(wp, 1.0);
    let puv = pc.xy / pc.w * vec2f(0.5, -0.5) + 0.5;
    var valid = pc.w > 0.0 && puv.x > 0.0 && puv.x < 1.0 && puv.y > 0.0 && puv.y < 1.0 && G.rt.x > 1.5;
    var hist = vec4f(0.0);
    if (valid) {
        let pz = textureSampleLevel(t3, samp_clamp, puv, 0.0).r;
        valid = abs(pz - pc.w) < 0.03 + 0.04 * pc.w;
        hist = textureSampleLevel(t1, samp_clamp, puv, 0.0);
    }
    // this frame's samples around here that lie on the same surface
    var sum = vec4f(0.0);
    var wsum = 0.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            let n = q + vec2i(i, j);
            if (n.x < 0 || n.y < 0 || n.x >= dims.x || n.y >= dims.y) { continue; }
            let zn = textureLoad(t2, min(traced_px(n), sdims - 1), 0).r;
            let w = 1.0 / (1.0 + abs(zn - z) / (0.02 + 0.02 * z) * 4.0);
            if (w > 0.25) {
                sum += textureLoad(t0, n, 0) * w;
                wsum += w;
            }
        }
    }
    let avg = sum / max(wsum, 1e-4);
    var acc: vec4f;
    if (valid) {
        // history that disagrees badly with everything around it is a shadow that has moved on
        hist.a = clamp(hist.a, avg.a - 0.4, avg.a + 0.4);
        hist = vec4f(clamp(hist.rgb, avg.rgb * 0.4, avg.rgb * 2.5 + 0.01), hist.a);
        acc = mix(hist, fresh, vec4f(vec3f(0.07), 0.14));
    } else {
        // nothing to build on (first frame, or newly uncovered): lean on the neighbours
        acc = mix(fresh, avg, 0.7);
    }
    o.acc = max(acc, vec4f(0.0));
    return o;
}

// Edge-aware blur. `depth` matches `src` in size and holds the view depth each of its pixels was traced at.
fn filt(src: texture_2d<f32>, depth: texture_2d<f32>, px: vec2i, step: i32) -> vec4f {
    let dims = vec2i(textureDimensions(src));
    let z = textureLoad(depth, px, 0).r;
    let c = textureLoad(src, px, 0);
    if (z > 900.0) { return c; }
    // how fast depth changes across this surface: a floor seen at a glancing angle is still one surface
    let zx = min(abs(textureLoad(depth, min(px + vec2i(1, 0), dims - 1), 0).r - z), abs(textureLoad(depth, max(px - vec2i(1, 0), vec2i(0)), 0).r - z));
    let zy = min(abs(textureLoad(depth, min(px + vec2i(0, 1), dims - 1), 0).r - z), abs(textureLoad(depth, max(px - vec2i(0, 1), vec2i(0)), 0).r - z));
    let tol = 0.012 + 0.008 * z + (zx + zy) * f32(step) * 2.0;
    var sum = c;
    var wsum = 1.0;
    for (var j = -1; j <= 1; j++) {
        for (var i = -1; i <= 1; i++) {
            if (i == 0 && j == 0) { continue; }
            let n = px + vec2i(i, j) * step;
            if (n.x < 0 || n.y < 0 || n.x >= dims.x || n.y >= dims.y) { continue; }
            let w = saturate(1.0 - abs(textureLoad(depth, n, 0).r - z) / tol) * select(0.7, 1.0, i == 0 || j == 0);
            sum += textureLoad(src, n, 0) * w;
            wsum += w;
        }
    }
    return sum / wsum;
}

// t0 = accumulated, t1 = its depth. A narrow pass for everything ...
@fragment
fn fs_rt_filter_a(in: VOut) -> @location(0) vec4f {
    return filt(t0, t1, vec2i(in.pos.xy), 1);
}

// ... and a wide one for the bounce light only: shadows keep their edges. The depth goes out alongside,
// for the lit shaders to match their fragments against.
@fragment
fn fs_rt_filter_b(in: VOut) -> TOut {
    let px = vec2i(in.pos.xy);
    let wide = filt(t0, t1, px, 3);
    var o: TOut;
    o.acc = vec4f(wide.rgb, textureLoad(t0, px, 0).a);
    o.depth = vec4f(textureLoad(t1, px, 0).r, 0.0, 0.0, 1.0);
    return o;
}

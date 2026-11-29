// Post-processing chain. Group 2 carries the pass inputs.
@group(2) @binding(0) var t0: texture_2d<f32>;
@group(2) @binding(1) var t1: texture_2d<f32>;
@group(2) @binding(2) var t2: texture_2d<f32>;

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

// ------------------------------------------------------------------ SSAO (t0 = linear depth)
fn view_pos(px: vec2i, dims: vec2i) -> vec3f {
    let c = clamp(px, vec2i(0), dims - 1);
    let z = min(textureLoad(t0, c, 0).r, 5000.0);
    let uv = (vec2f(c) + 0.5) / vec2f(dims);
    let dir = view_ray(uv);
    let t = z / max(dot(dir, G.cam_fwd.xyz), 1e-3);
    return dir * t; // camera-relative world space
}

@fragment
fn fs_ssao(in: VOut) -> @location(0) vec4f {
    let dims = vec2i(textureDimensions(t0));
    let px = vec2i(in.uv * vec2f(dims));
    let p = view_pos(px, dims);
    let z = dot(p, G.cam_fwd.xyz);
    if (z > 400.0) {
        return vec4f(1.0);
    }
    // normal from the smaller of the two finite differences in each axis
    let pr = view_pos(px + vec2i(1, 0), dims) - p;
    let pl = p - view_pos(px - vec2i(1, 0), dims);
    let pu = view_pos(px + vec2i(0, 1), dims) - p;
    let pd = p - view_pos(px - vec2i(0, 1), dims);
    var dx = pr;
    if (abs(dot(pl, G.cam_fwd.xyz)) < abs(dot(pr, G.cam_fwd.xyz))) { dx = pl; }
    var dy = pu;
    if (abs(dot(pd, G.cam_fwd.xyz)) < abs(dot(pu, G.cam_fwd.xyz))) { dy = pd; }
    let n = normalize(cross(dy, dx));
    let radius = clamp(0.25 + z * 0.03, 0.3, 1.6);
    // projected radius in pixels
    let rpx = radius * f32(dims.y) * 0.9 / z;
    let rot = ign(in.pos.xy) * 6.283;
    var occ = 0.0;
    let N = 10;
    for (var i = 0; i < N; i++) {
        let fi = (f32(i) + 0.5) / f32(N);
        let ang = rot + fi * 6.283 * 2.618;
        let r = sqrt(fi) * rpx;
        let sp = px + vec2i(vec2f(cos(ang), sin(ang)) * max(r, 1.5));
        let q = view_pos(sp, dims);
        let v = q - p;
        let d2 = dot(v, v);
        let vn = dot(v, n);
        occ += max(vn - 0.02 * z * 0.2 - 0.01, 0.0) / (d2 + 0.02) * smoothstep(radius * 1.8, radius * 0.6, sqrt(d2));
    }
    let ao = saturate(1.0 - occ / f32(N) * 1.25);
    return vec4f(ao, z, 0.0, 1.0);
}

// depth-aware blur (t0 = raw ao with depth in g)
@fragment
fn fs_ssao_blur(in: VOut) -> @location(0) vec4f {
    let dims = vec2i(textureDimensions(t0));
    let px = vec2i(in.uv * vec2f(dims));
    let c = textureLoad(t0, px, 0);
    var sum = 0.0;
    var wsum = 0.0;
    for (var y = -2; y <= 2; y++) {
        for (var x = -2; x <= 2; x++) {
            let s = textureLoad(t0, clamp(px + vec2i(x, y), vec2i(0), dims - 1), 0);
            let w = 1.0 / (0.02 + abs(s.g - c.g) / max(c.g * 0.03, 0.02));
            sum += s.r * w;
            wsum += w;
        }
    }
    let ao = sum / wsum;
    return vec4f(ao * ao, 0.0, 0.0, 1.0);
}

// ------------------------------------------------------------------ fog + volumetric sun shafts (t0 = scene, t1 = depth)
fn fog_density(y: f32) -> f32 {
    return G.fog_color.a * exp(-max(y - G.fog_params.y, -4.0) * G.fog_params.x);
}

@fragment
fn fs_fog(in: VOut) -> @location(0) vec4f {
    // rendered at half resolution: take the depth of the matching full-res pixel
    let px = min(vec2i(in.pos.xy) * 2, vec2i(textureDimensions(t1)) - 1);
    let z = textureLoad(t1, px, 0).r;
    let dir = view_ray(in.uv);
    let cosf = max(dot(dir, G.cam_fwd.xyz), 1e-3);
    let tmax = min(z / cosf, 6000.0);
    let cam = G.cam_pos.xyz;
    let sun = G.sun_dir.xyz;
    let cs = dot(dir, sun);
    let g = 0.72;
    let hg = (1.0 - g * g) / pow(1.0 + g * g - 2.0 * g * cs, 1.5) * 0.25;
    let phase = 0.22 + min(hg, 2.2) * 0.62;
    let amb = G.fog_color.rgb;
    let sun_l = G.sun_color.rgb * phase * G.fog_params.z;

    let march = min(tmax, G.fog_params.w);
    let STEPS = 22;
    let jitter = ign(in.pos.xy + vec2f(G.misc.z * 5.588, G.misc.z * 3.17));
    var T = 1.0;
    var L = vec3f(0.0);
    // exponential step distribution: denser near the camera
    var t_prev = 0.0;
    for (var i = 0; i < STEPS; i++) {
        let f = (f32(i) + jitter) / f32(STEPS);
        let t = march * f * f;
        let f1 = (f32(i) + 1.0) / f32(STEPS);
        let t_next = march * f1 * f1;
        let dt = t_next - t_prev;
        t_prev = t_next;
        let p = cam + dir * t;
        // rain hangs as a veil at a distance: what is near stays crisp
        let dens = fog_density(p.y) * mix(1.0, smoothstep(4.0, 70.0, t), G.weather.x * 0.9);
        let sh = sun_shadow_fast(p, t);
        let tr = exp(-dens * dt);
        // the headlamps light the mist (and the rain in it) inside their cones
        var hl = vec3f(0.0);
        if (G.lamp_pos[0].w + G.lamp_pos[1].w > 0.0 && t < 70.0) {
            for (var k = 0; k < 2; k++) {
                let d = p - G.lamp_pos[k].xyz;
                let dd = dot(d, d);
                let cone = dot(d * inverseSqrt(max(dd, 1e-4)), G.lamp_dir[k].xyz);
                hl += vec3f(1.0, 0.88, 0.66) * G.lamp_pos[k].w * smoothstep(G.lamp_dir[k].w, 0.985, cone) / (1.0 + dd * 0.07);
            }
        }
        // street lamps light the mist under them. The light comes from the baked map of the ground (one look-up
        // a step, whatever the number of lamps, and no glow leaks through a house); it is strongest at the
        // height the lamps hang and gone above them. The bright heart round each bulb is its glare.
        if (G.pl_info.x > 0.0) {
            let e = textureSampleLevel(lamp_tex, samp_clamp, world_uv(p.xz), 0.0).rgb;
            if (e.r > 0.004) {
                let hgt = p.y - base_height(p.xz);
                let prof = mix(0.05, 0.13, saturate(hgt / 6.0)) * (1.0 - smoothstep(6.5, 10.0, hgt));
                L += T * (1.0 - tr) * e * e * (8.0 * prof * G.pl_info.x);
            }
        }
        // (the beams are cut by whatever stands in them: trunks throw dark bars through the lit mist)
        if (hl.x > 0.0) { hl *= lamp_shadow(p, 1); }
        L += T * (1.0 - tr) * (amb + sun_l * sh + hl * (0.03 + 0.1 * G.weather.x));
        T *= tr;
    }
    if (tmax > march) {
        // analytic remainder (unshadowed)
        let k = G.fog_params.x;
        let d0 = G.fog_color.a * exp(-(cam.y - G.fog_params.y) * k);
        let a = k * dir.y;
        var tau = 0.0;
        if (abs(a) > 1e-4) {
            tau = d0 * (exp(-a * march) - exp(-a * tmax)) / a;
        } else {
            tau = d0 * (tmax - march);
        }
        let tr = exp(-max(tau, 0.0));
        L += T * (1.0 - tr) * (amb + sun_l * 0.85);
        T *= tr;
    }
    if (z > 5000.0) {
        // the sky keeps its clouds: haze veils it, it does not paint it over
        let t2 = pow(T, 0.3);
        L *= (1.0 - t2) / max(1.0 - T, 1e-4);
        T = t2;
    } else {
        // aerial perspective: the air itself, whatever the mist is doing. Each hundred metres of it takes
        // a share of the contrast and gives the colour of the sky low down in return: the far wall of the
        // forest is paler and bluer than the near one, and the hills behind it paler again
        let ta = exp(-max(tmax - 30.0, 0.0) * 0.0027 * (1.0 - 0.6 * G.weather.x));
        let air = mix(G.amb_horizon.rgb, G.amb_sky.rgb, 0.42) * 0.72 + sun_l * 0.16;
        L += T * (1.0 - ta) * air;
        T *= ta;
    }
    return vec4f(L, T);
}

// Depth-aware upsample of the half-res scattering buffer and composite (t0 = scene, t1 = fog, t2 = depth).
@fragment
fn fs_fog_apply(in: VOut) -> @location(0) vec4f {
    let px = vec2i(in.pos.xy);
    var scene = textureLoad(t0, px, 0).rgb;
    // Nothing that is not a number, and no single pixel hundreds of times brighter than daylight, may go
    // on to the bloom: there it becomes a white star. (Drivers differ in what pow() of a negative or a
    // normalize() of nothing returns; this is where all of them are made the same.)
    if (!(scene.x >= 0.0 && scene.y >= 0.0 && scene.z >= 0.0) || scene.x > 1e6 || scene.y > 1e6 || scene.z > 1e6) { scene = vec3f(0.0); }
    scene *= min(1.0, 26.0 / max(luma(scene), 1e-4));
    let z = textureLoad(t2, px, 0).r;
    let dh = vec2i(textureDimensions(t1));
    let df = vec2i(textureDimensions(t2));
    let fp = in.pos.xy * 0.5 - 0.5;
    let base = vec2i(floor(fp));
    var acc = vec4f(0.0);
    var wsum = 0.0;
    var best = vec4f(0.0, 0.0, 0.0, 1.0);
    var best_dz = 1e9;
    var best_z = 1.0;
    for (var y = -1; y <= 2; y++) {
        for (var x = -1; x <= 2; x++) {
            let c = clamp(base + vec2i(x, y), vec2i(0), dh - 1);
            let f = textureLoad(t1, c, 0);
            let zc = textureLoad(t2, min(c * 2, df - 1), 0).r;
            let d = (vec2f(c) - fp) * 0.6;
            let ws = exp(-dot(d, d));
            let wz = 1.0 / (1.0 + abs(min(zc, 3000.0) - min(z, 3000.0)) / (0.04 * min(z, 3000.0) + 0.15));
            acc += f * ws * wz;
            wsum += ws * wz;
            let dz = abs(min(zc, 6000.0) - z);
            if (dz < best_dz) { best_dz = dz; best = f; best_z = min(zc, 6000.0); }
        }
    }
    var fog = acc / max(wsum, 1e-5);
    if (wsum < 0.4) {
        // A leaf, a wire or a grass tip one pixel wide has no sample of its own depth in the half-size
        // buffer: every neighbour there belongs to what lies behind it. Taking their haze as it is put
        // the glow of the far sky on a near, dark leaf: a white speck. The nearest sample in depth is
        // cut down to the share of its haze that lies in front of this pixel instead.
        let r = clamp(z / max(best_z, 1e-3), 0.0, 1.0);
        let t1 = pow(clamp(best.a, 1e-4, 1.0), r);
        let own = vec4f(best.rgb * (1.0 - t1) / max(1.0 - best.a, 1e-3), t1);
        fog = mix(own, fog, smoothstep(0.1, 0.4, wsum));
    }
    if (!(fog.x >= 0.0 && fog.y >= 0.0 && fog.z >= 0.0 && fog.a >= 0.0)) { fog = vec4f(0.0, 0.0, 0.0, 1.0); }
    return vec4f(scene * fog.a + min(fog.rgb, vec3f(60.0)), 1.0);
}

// ------------------------------------------------------------------ bloom
@fragment
fn fs_bloom_down_first(in: VOut) -> @location(0) vec4f {
    let ts = 1.0 / vec2f(textureDimensions(t0));
    // each tap weighted down by its own brightness: one runaway pixel must not light up a whole halo
    var c = vec3f(0.0);
    var wsum = 0.0;
    for (var i = 0; i < 4; i++) {
        let o = vec2f(f32(i % 2) * 2.0 - 1.0, f32(i / 2) * 2.0 - 1.0);
        var t = min(textureSampleLevel(t0, samp_clamp, in.uv + o * ts, 0.0).rgb, vec3f(60.0));
        if (!(t.x >= 0.0 && t.y >= 0.0 && t.z >= 0.0)) { t = vec3f(0.0); }
        let w = 1.0 / (1.0 + luma(t) * G.misc.x);
        c += t * w;
        wsum += w;
    }
    c /= wsum;
    // soft knee threshold in exposed space
    let l = luma(c) * G.misc.x;
    let k = smoothstep(0.75, 2.2, l);
    return vec4f(c * k, 1.0);
}

@fragment
fn fs_bloom_down(in: VOut) -> @location(0) vec4f {
    let ts = 1.0 / vec2f(textureDimensions(t0));
    var c = textureSampleLevel(t0, samp_clamp, in.uv, 0.0).rgb * 4.0;
    c += textureSampleLevel(t0, samp_clamp, in.uv + vec2f(-1.0, -1.0) * ts, 0.0).rgb;
    c += textureSampleLevel(t0, samp_clamp, in.uv + vec2f(1.0, -1.0) * ts, 0.0).rgb;
    c += textureSampleLevel(t0, samp_clamp, in.uv + vec2f(-1.0, 1.0) * ts, 0.0).rgb;
    c += textureSampleLevel(t0, samp_clamp, in.uv + vec2f(1.0, 1.0) * ts, 0.0).rgb;
    return vec4f(c / 8.0, 1.0);
}

@fragment
fn fs_bloom_up(in: VOut) -> @location(0) vec4f {
    let ts = 1.0 / vec2f(textureDimensions(t0));
    var c = textureSampleLevel(t0, samp_clamp, in.uv, 0.0).rgb * 4.0;
    c += textureSampleLevel(t0, samp_clamp, in.uv + vec2f(-1.0, 0.0) * ts, 0.0).rgb * 2.0;
    c += textureSampleLevel(t0, samp_clamp, in.uv + vec2f(1.0, 0.0) * ts, 0.0).rgb * 2.0;
    c += textureSampleLevel(t0, samp_clamp, in.uv + vec2f(0.0, -1.0) * ts, 0.0).rgb * 2.0;
    c += textureSampleLevel(t0, samp_clamp, in.uv + vec2f(0.0, 1.0) * ts, 0.0).rgb * 2.0;
    c += textureSampleLevel(t0, samp_clamp, in.uv + vec2f(-1.0, -1.0) * ts, 0.0).rgb;
    c += textureSampleLevel(t0, samp_clamp, in.uv + vec2f(1.0, -1.0) * ts, 0.0).rgb;
    c += textureSampleLevel(t0, samp_clamp, in.uv + vec2f(-1.0, 1.0) * ts, 0.0).rgb;
    c += textureSampleLevel(t0, samp_clamp, in.uv + vec2f(1.0, 1.0) * ts, 0.0).rgb;
    return vec4f(c / 16.0, 1.0);
}

// ------------------------------------------------------------------ tonemap + grade (t0 = hdr, t1 = bloom)
fn aces(x: vec3f) -> vec3f {
    // Stephen Hill's fitted ACES (RRT+ODT)
    let m1 = mat3x3f(vec3f(0.59719, 0.07600, 0.02840), vec3f(0.35458, 0.90834, 0.13383), vec3f(0.04823, 0.01566, 0.83777));
    let m2 = mat3x3f(vec3f(1.60475, -0.10208, -0.00327), vec3f(-0.53108, 1.10813, -0.07276), vec3f(-0.07367, -0.00605, 1.07602));
    let v = m1 * x;
    let a = v * (v + 0.0245786) - 0.000090537;
    let b = v * (0.983729 * v + 0.4329510) + 0.238081;
    return clamp(m2 * (a / b), vec3f(0.0), vec3f(1.0));
}

@fragment
fn fs_tonemap(in: VOut) -> @location(0) vec4f {
    var c = textureSampleLevel(t0, samp_clamp, in.uv, 0.0).rgb;
    let bloom = textureSampleLevel(t1, samp_clamp, in.uv, 0.0).rgb;
    c = c + bloom * 0.085;
    c *= G.misc.x;
    // vignette
    let q = in.uv - 0.5;
    let vig = 1.0 - dot(q, q) * 0.55;
    c *= vig * vig;
    if (!(c.x >= 0.0 && c.y >= 0.0 && c.z >= 0.0)) { c = vec3f(0.0); }
    c = aces(min(c, vec3f(400.0)) * 1.22);
    var g = pow(c, vec3f(1.0 / 2.2));
    // the grade: a firmer curve with real blacks, livelier mid colours, warm light and olive shade
    g = mix(g, g * g * (3.0 - 2.0 * g), mix(0.16, 0.42, saturate(G.sun_dir.w * 1.5)));
    g = max(g - 0.012, vec3f(0.0)) / 0.988;
    let l = luma(g);
    let sat = max(g.r, max(g.g, g.b)) - min(g.r, min(g.g, g.b));
    g = mix(vec3f(l), g, 1.0 + 0.3 * (1.0 - sat) * smoothstep(0.02, 0.25, l));
    g *= mix(vec3f(1.0), vec3f(1.035, 1.0, 0.93), l * l);
    g += (1.0 - l) * (1.0 - l) * vec3f(0.008, 0.004, -0.006) * smoothstep(0.0, 0.08, l);
    c = saturate3(g);
    // dither to hide banding
    c += (ign(in.pos.xy + 13.0) - 0.5) / 255.0;
    return vec4f(c, luma(c));
}

fn saturate3(v: vec3f) -> vec3f {
    return clamp(v, vec3f(0.0), vec3f(1.0));
}

// ------------------------------------------------------------------ FXAA (t0 = ldr with luma in alpha)
@fragment
fn fs_fxaa(in: VOut) -> @location(0) vec4f {
    let ts = 1.0 / vec2f(textureDimensions(t0));
    let uv = in.uv;
    let m = textureSampleLevel(t0, samp_clamp, uv, 0.0);
    let lnw = textureSampleLevel(t0, samp_clamp, uv + vec2f(-0.5, -0.5) * ts, 0.0).a;
    let lne = textureSampleLevel(t0, samp_clamp, uv + vec2f(0.5, -0.5) * ts, 0.0).a;
    let lsw = textureSampleLevel(t0, samp_clamp, uv + vec2f(-0.5, 0.5) * ts, 0.0).a;
    let lse = textureSampleLevel(t0, samp_clamp, uv + vec2f(0.5, 0.5) * ts, 0.0).a;
    let lm = m.a;
    let lmin = min(lm, min(min(lnw, lne), min(lsw, lse)));
    let lmax = max(lm, max(max(lnw, lne), max(lsw, lse)));
    if (lmax - lmin < max(0.035, lmax * 0.1)) {
        // no edge to smooth here: give back the fine contrast the upscale blurred away
        let n = textureSampleLevel(t0, samp_clamp, uv + vec2f(0.0, -1.0) * ts, 0.0).rgb + textureSampleLevel(t0, samp_clamp, uv + vec2f(0.0, 1.0) * ts, 0.0).rgb
            + textureSampleLevel(t0, samp_clamp, uv + vec2f(-1.0, 0.0) * ts, 0.0).rgb + textureSampleLevel(t0, samp_clamp, uv + vec2f(1.0, 0.0) * ts, 0.0).rgb;
        let sharp = m.rgb + (m.rgb - n * 0.25) * 0.16;
        return vec4f(clamp(sharp, m.rgb - 0.06, m.rgb + 0.06), 1.0);
    }
    var dir = vec2f(-((lnw + lne) - (lsw + lse)), (lnw + lsw) - (lne + lse));
    let reduce = max((lnw + lne + lsw + lse) * 0.03, 1.0 / 128.0);
    let rcp = 1.0 / (min(abs(dir.x), abs(dir.y)) + reduce);
    dir = clamp(dir * rcp, vec2f(-6.0), vec2f(6.0)) * ts;
    let a = 0.5 * (textureSampleLevel(t0, samp_clamp, uv + dir * (1.0 / 3.0 - 0.5), 0.0).rgb + textureSampleLevel(t0, samp_clamp, uv + dir * (2.0 / 3.0 - 0.5), 0.0).rgb);
    let b = a * 0.5 + 0.25 * (textureSampleLevel(t0, samp_clamp, uv + dir * -0.5, 0.0).rgb + textureSampleLevel(t0, samp_clamp, uv + dir * 0.5, 0.0).rgb);
    let lb = luma(b);
    if (lb < lmin || lb > lmax) {
        return vec4f(a, 1.0);
    }
    return vec4f(b, 1.0);
}

@fragment
fn fs_copy(in: VOut) -> @location(0) vec4f {
    return vec4f(textureSampleLevel(t0, samp_clamp, in.uv, 0.0).rgb, 1.0);
}

// Water surface: rivers and puddles share one mechanism - a water table that shows wherever
// it lies above the (deformed) ground. Group 2: t0 = opaque scene colour, t1 = linear depth.
@group(2) @binding(0) var t0: texture_2d<f32>;
@group(2) @binding(1) var t1: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4f,
    @location(0) wp: vec3f,
};

fn water_vertex(ij: vec2f, inst: vec4f) -> VOut {
    let n = G.quality.x;
    let s = inst.z;
    let half = n * 0.5 * s;
    let p0 = inst.xy + ij * s;
    let cam = P.cam_pos.xz;
    let d = max(abs(p0.x - cam.x), abs(p0.y - cam.y));
    let m1 = half - 2.0 * s;
    let m0 = m1 * 0.78;
    let k = saturate((d - m0) / (m1 - m0));
    let fr = fract(ij * 0.5) * 2.0;
    var xz = inst.xy + (ij - fr * k) * s;
    xz = clamp(xz, vec2f(-HALF), vec2f(HALF));
    let rel = textureSampleLevel(water_tex, samp_clamp, world_uv(xz), 0.0).r;
    var o: VOut;
    o.wp = vec3f(xz.x, base_height(xz) + rel + G.weather.z + ripple_sim(xz).x, xz.y);
    o.pos = P.view_proj * vec4f(o.wp, 1.0);
    return o;
}

@vertex
fn vs(@location(0) ij: vec2f, @location(1) inst: vec4f) -> VOut {
    return water_vertex(ij, inst);
}

// The mirror pass must not even start its (costly) fragment shader over dry land: the grid covers the
// whole terrain, the water a few per cent of it. Vertices well above the water table are thrown away.
@vertex
fn vs_mirror(@location(0) ij: vec2f, @location(1) inst: vec4f) -> VOut {
    var o = water_vertex(ij, inst);
    let xz = o.wp.xz;
    let rel = textureSampleLevel(water_tex, samp_clamp, world_uv(xz), 0.0).r;
    if (rel + G.weather.z - deform_at(xz, 0.0) < -(0.25 + 1.5 * inst.z)) {
        o.pos = vec4f(0.0);
    }
    return o;
}

fn ripple(uv: vec2f) -> vec2f {
    return textureSample(tex_normal, samp_repeat, uv, 24).xy * 2.0 - 1.0;
}

@fragment
fn fs(in: VOut) -> @location(0) vec4f {
    let xz = in.wp.xz;
    let uvw = world_uv(xz);
    let wat = textureSampleLevel(water_tex, samp_clamp, uvw, 0.0);
    let d0 = deform_at(xz, 0.0);
    // waves made by the truck, by debris and by falling spray; silt they stirred up
    var rs = vec2f(0.0);
    var rgrad = vec2f(0.0);
    let rd = abs(xz - G.veh_pos.xz);
    if (max(rd.x, rd.y) < 14.6) {
        rs = ripple_sim(xz);
        let re = 0.125;
        rgrad = vec2f(ripple_sim(xz + vec2f(re, 0.0)).x - ripple_sim(xz - vec2f(re, 0.0)).x, ripple_sim(xz + vec2f(0.0, re)).x - ripple_sim(xz - vec2f(0.0, re)).x) / (2.0 * re);
    }
    let depth = wat.r + G.weather.z + rs.x - d0;
    if (depth < 0.003) { discard; }
    let sp = textureSampleLevel(splat_tex, samp_clamp, uvw, 0.0);
    let aux = textureSampleLevel(aux_tex, samp_clamp, uvw, 0.0);
    let t = G.cam_pos.w;
    let flow = wat.gb;
    let fl = length(flow);
    // two flow-advected ripple layers + a fine wind layer
    let ph = fract(t * 0.25);
    let ph2 = fract(t * 0.25 + 0.5);
    let n1 = ripple(xz * 0.42 - flow * ph * 1.6) * (1.0 - abs(ph * 2.0 - 1.0)) + ripple(xz * 0.42 + vec2f(0.37, 0.11) - flow * ph2 * 1.6) * (1.0 - abs(ph2 * 2.0 - 1.0));
    let n2 = ripple(xz * 1.35 + vec2f(t * 0.035, t * 0.022));
    let n3 = ripple(xz * 3.1 - vec2f(t * 0.05, -t * 0.03));
    let amp = 0.035 + fl * 0.24 + 0.02 * G.wind.z;
    let nxy = (n1 * 0.9 + n2 * 0.55 + n3 * 0.35) * amp - rgrad * 0.7;
    let n = normalize(vec3f(nxy.x, 1.0, nxy.y));

    let to_cam = G.cam_pos.xyz - in.wp;
    let vdist = length(to_cam);
    let v = to_cam / vdist;
    let ndv = max(dot(n, v), 0.02);
    let fres = 0.02 + 0.98 * pow(saturate(1.0 - ndv), 5.0);
    let frag_z = dot(-to_cam, G.cam_fwd.xyz);
    let screen_uv = in.pos.xy * G.screen.zw;

    // ---- refraction
    let thick_v = depth / max(v.y, 0.12);
    var ruv = screen_uv + nxy * 0.6 * saturate(depth * 6.0) / max(frag_z * 0.25, 1.0);
    let rz = textureSampleLevel(t1, samp_clamp, ruv, 0.0).r;
    if (rz < frag_z) { ruv = screen_uv; }
    let behind = textureSampleLevel(t0, samp_clamp, ruv, 0.0).rgb;
    // turbidity: puddles in mud are opaque brown, the river is clear, tea-coloured
    // (running water carries the silt of a ford away: it only clouds when something stirs it)
    let still = 1.0 - saturate(fl * 3.0);
    let muddy = saturate(sp.g * 1.6 * (0.12 + 0.88 * still) + still * 0.35 + rs.y * 1.3);
    let k_abs = mix(vec3f(0.9, 0.55, 0.42), vec3f(3.2, 3.8, 4.8), muddy);
    let trans = exp(-k_abs * thick_v);
    let sh = sun_shadow(in.wp, vec3f(0.0, 1.0, 0.0), vdist);
    let lit = G.sun_color.rgb * sh * max(G.sun_dir.y, 0.0) * 0.32 + ambient_irradiance(vec3f(0.0, 1.0, 0.0)) * mix(0.3, 1.0, aux.g);
    // (under a grey sky a muddy puddle is dark brown with the sky lying on it, not milky coffee)
    let scat_col = mix(vec3f(0.035, 0.045, 0.028), vec3f(0.13, 0.092, 0.052) * (1.0 - 0.5 * G.weather.w), muddy) * lit;
    var col = behind * trans + scat_col * (vec3f(1.0) - trans);

    // ---- reflection: screen-space ray march, falling back to the analytic environment
    let r = reflect(-v, n);
    var refl = env_color(r, 0.02) * mix(0.35, 1.0, aux.g);
    var hit = 0.0;
    var tprev = 0.0;
    var tcur = 0.35;
    for (var i = 0; i < 22; i++) {
        let p = in.wp + r * tcur;
        let clip = G.view_proj * vec4f(p, 1.0);
        if (clip.w <= 0.0) { break; }
        let suv = clip.xy / clip.w * vec2f(0.5, -0.5) + 0.5;
        if (suv.x < 0.0 || suv.x > 1.0 || suv.y < 0.0 || suv.y > 1.0) { break; }
        let pz = dot(p - G.cam_pos.xyz, G.cam_fwd.xyz);
        let sz = textureSampleLevel(t1, samp_clamp, suv, 0.0).r;
        if (sz > 20000.0 && i > 8) {
            // open sky: take the rendered sky (with clouds)
            refl = textureSampleLevel(t0, samp_clamp, suv, 0.0).rgb;
            hit = 1.0;
            break;
        }
        if (pz > sz + 0.05) {
            if (pz - sz < 1.0 + tcur * 0.35) {
                // refine
                var a = tprev;
                var b = tcur;
                var best = suv;
                for (var j = 0; j < 4; j++) {
                    let m = (a + b) * 0.5;
                    let pm = in.wp + r * m;
                    let cm = G.view_proj * vec4f(pm, 1.0);
                    let um = cm.xy / cm.w * vec2f(0.5, -0.5) + 0.5;
                    let zm = dot(pm - G.cam_pos.xyz, G.cam_fwd.xyz);
                    let szm = textureSampleLevel(t1, samp_clamp, um, 0.0).r;
                    if (zm > szm) { b = m; best = um; } else { a = m; }
                }
                let edge = smoothstep(0.0, 0.08, best.x) * smoothstep(1.0, 0.92, best.x) * smoothstep(0.0, 0.08, best.y);
                refl = mix(refl, textureSampleLevel(t0, samp_clamp, best, 0.0).rgb, edge);
                hit = 1.0;
            }
            break;
        }
        tprev = tcur;
        tcur = tcur * 1.32 + 0.12;
    }
    if (hit < 0.5) {
        // nothing on screen along the mirror ray: take what the traced mirror pass found for this pixel
        // (trees above the frame, the far bank behind the truck)
        let m = rt_mirror(in.pos.xy);
        refl = mix(refl, m.rgb, m.a);
    }
    col = mix(col, refl, fres);
    // sun glitter
    let h = normalize(v + G.sun_dir.xyz);
    let ndh = saturate(dot(n, h));
    col += G.sun_color.rgb * sh * d_ggx(ndh, 0.012) * 0.02 * fres * 6.0;
    // headlights glinting on the water
    var s: Surf;
    s.albedo = vec3f(0.02);
    s.n = n;
    s.rough = 0.08;
    s.metal = 0.0;
    s.ao = 1.0;
    s.sky_vis = 1.0;
    s.translucency = 0.0;
    s.clearcoat = 0.0;
    col += headlights(s, in.wp, v);
    // foam where fast water runs shallow
    // (thin streaks drawn out along the current, not blobs)
    let fdir = flow / max(fl, 1e-3);
    let fq = vec2f(dot(xz, fdir) * 0.55 - t * fl * 1.1, dot(xz, vec2f(-fdir.y, fdir.x)) * 3.4);
    let foam_n = fbm(fq * 1.6) * 0.7 + vnoise(fq * vec2f(5.0, 9.0)) * 0.3;
    let foam = smoothstep(0.56, 0.78, foam_n) * saturate(fl * 1.1 - 0.35) * smoothstep(0.3, 0.04, depth) * smoothstep(0.004, 0.03, depth);
    col = mix(col, lit * 0.7, foam * 0.5);
    // churned water froths where the waves are steep
    let steep = length(rgrad);
    let froth_n = vnoise(xz * 11.0 + vec2f(t * 0.7, -t * 0.5)) * 0.6 + vnoise(xz * 27.0 - vec2f(t * 0.9, t * 0.4)) * 0.4;
    let froth = smoothstep(0.38, 0.95, steep * (0.6 + froth_n) + rs.y * 0.25 * froth_n) * smoothstep(0.004, 0.03, depth);
    col = mix(col, mix(lit * 0.8, lit * vec3f(0.5, 0.4, 0.28), saturate(muddy * 1.2)), froth * 0.8);
    let edge_a = smoothstep(0.003, 0.02, depth);
    return vec4f(col, edge_a);
}

// The mirror pass: one ray per pixel of water, into the real scene. Drawn at half resolution into its
// own buffer, which the water (above) then reads.
@fragment
fn fs_mirror(in: VOut) -> @location(0) vec4f {
    let xz = in.wp.xz;
    let uvw = world_uv(xz);
    let wat = textureSampleLevel(water_tex, samp_clamp, uvw, 0.0);
    let depth = wat.r + G.weather.z - deform_at(xz, 0.0);
    let to_cam = G.cam_pos.xyz - in.wp;
    let frag_z = dot(-to_cam, G.cam_fwd.xyz);
    // hidden behind something, or dry: no ray
    let scene_z = textureSampleLevel(t1, samp_clamp, in.pos.xy * 2.0 * G.screen.zw, 0.0).r;
    if (depth < 0.003 || frag_z > scene_z + 0.3 || !RT_RAYS) { discard; }
    let t = G.cam_pos.w;
    let flow = wat.gb;
    let ph = fract(t * 0.25);
    let ph2 = fract(t * 0.25 + 0.5);
    let n1 = ripple(xz * 0.42 - flow * ph * 1.6) * (1.0 - abs(ph * 2.0 - 1.0)) + ripple(xz * 0.42 + vec2f(0.37, 0.11) - flow * ph2 * 1.6) * (1.0 - abs(ph2 * 2.0 - 1.0));
    let n2 = ripple(xz * 1.35 + vec2f(t * 0.035, t * 0.022));
    let amp = 0.035 + length(flow) * 0.24 + 0.02 * G.wind.z;
    let nxy = (n1 * 0.9 + n2 * 0.55) * amp;
    let n = normalize(vec3f(nxy.x, 1.0, nxy.y));
    var r = reflect(-normalize(to_cam), n);
    r.y = max(r.y, 0.02);
    let rr = rt_radiance(in.wp + vec3f(0.0, 0.03, 0.0), r, 220.0, env_color(r, 0.03), false);
    return vec4f(rr.rgb, 1.0);
}

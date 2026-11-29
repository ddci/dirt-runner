// Clipmap terrain: heights come from the base height map plus the dynamic deformation map.
struct VOut {
    @builtin(position) @invariant pos: vec4f,
    @location(0) wp: vec3f,
};

@vertex
fn vs(@location(0) ij: vec2f, @location(1) inst: vec4f) -> VOut {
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
    let y = ground_height(xz, inst.w + k);
    var o: VOut;
    o.wp = vec3f(xz.x, y, xz.y);
    o.pos = P.view_proj * vec4f(o.wp, 1.0);
    return o;
}

struct MatS {
    alb: vec3f,
    h: f32,
    nxy: vec2f,
    rough: f32,
    ao: f32,
};

fn smat(layer: i32, uv: vec2f, dx: vec2f, dy: vec2f) -> MatS {
    let a = textureSampleGrad(tex_albedo, samp_repeat, uv, layer, dx, dy);
    let b = textureSampleGrad(tex_normal, samp_repeat, uv, layer, dx, dy);
    return MatS(a.rgb, a.a, b.xy * 2.0 - 1.0, b.b, b.a);
}

@fragment
fn fs(in: VOut) -> @location(0) vec4f {
    let xz = in.wp.xz;
    let uv = world_uv(xz);
    let ddx_xz = dpdx(xz);
    let ddy_xz = dpdy(xz);
    let vdist = distance(G.cam_pos.xyz, in.wp);

    // ---- geometric normal from height gradients
    let e = HM_TEXEL;
    let gb = vec2f(base_height(xz + vec2f(e, 0.0)) - base_height(xz - vec2f(e, 0.0)), base_height(xz + vec2f(0.0, e)) - base_height(xz - vec2f(0.0, e))) / (2.0 * e);
    let fw = max(length(ddx_xz), length(ddy_xz));
    let dl = clamp(log2(fw / DEF_TEXEL), 0.0, 8.0);
    let de = DEF_TEXEL * exp2(dl);
    let d0 = deform_at(xz, dl);
    let gd = vec2f(deform_at(xz + vec2f(de, 0.0), dl) - deform_at(xz - vec2f(de, 0.0), dl), deform_at(xz + vec2f(0.0, de), dl) - deform_at(xz - vec2f(0.0, de), dl)) / (2.0 * de);
    let grad = gb + gd;
    // how far this point lies below the ground around it: the bottoms of ruts and hoof holes see less sky
    let d_wide = deform_at(xz, dl + 2.7);
    let cavity = saturate((d_wide - d0) * 11.0);
    let ridge = saturate((d0 - d_wide) * 9.0);
    let n_geo = normalize(vec3f(-grad.x, 1.0, -grad.y));

    // ---- material weights
    // the edge of a road wanders: grass creeps in here, gravel spills out there
    let fray = (vec2f(vnoise(xz * 0.9), vnoise(xz * 0.9 + vec2f(37.0, 11.0))) - 0.5) * 0.0032 + (vec2f(vnoise(xz * 4.3), vnoise(xz * 4.3 + vec2f(5.0, 71.0))) - 0.5) * 0.0009;
    let sp = textureSampleLevel(splat_tex, samp_clamp, uv + fray, 0.0);
    let aux = textureSampleLevel(aux_tex, samp_clamp, uv, 0.0);
    let wat = textureSampleLevel(water_tex, samp_clamp, uv, 0.0);
    let det = textureSampleLevel(detail_tex, samp_clamp, uv, 0.0);
    let n_lo = fbm(xz * 0.9);
    let n_hi = vnoise(xz * 6.0);
    var w_dirt = sp.r;
    var w_mud = sp.g;
    var w_rock = sp.b;
    var w_forest = sp.a;
    var w_grass = max(1.0 - w_dirt - w_mud - w_rock - w_forest, 0.0);
    let rain = G.weather.y;
    var wet = saturate(aux.r + rain * 0.8);
    let sunk = -d0;
    // water line: ground at or below the water table is soaked
    let water_depth = wat.r + G.weather.z - d0;
    let soak = smoothstep(-0.10, 0.0, water_depth);
    wet = max(wet, soak);
    // trampled / cut ground reveals soil
    let cut = smoothstep(0.008, 0.035, sunk + (n_hi - 0.5) * 0.006);
    let soft = w_grass + w_forest;
    w_mud += soft * cut * wet;
    w_dirt += soft * cut * (1.0 - wet);
    w_grass *= 1.0 - cut;
    w_forest *= 1.0 - cut;
    // berms of displaced soil
    let berm = smoothstep(0.005, 0.03, d0);
    w_mud = max(w_mud, berm * saturate(sp.g * 3.0 + wet));
    // nothing raises the ground but mud: berms pushed up by the tyres and lumps flung from them
    let lump = smoothstep(0.004, 0.02, d0);
    w_dirt *= 1.0 - lump; w_rock *= 1.0 - lump; w_grass *= 1.0 - lump; w_forest *= 1.0 - lump;
    w_mud = max(w_mud, lump);
    // packed dirt that has been churned while wet turns to mud
    let churn = smoothstep(0.015, 0.05, sunk) * wet;
    w_mud += w_dirt * churn;
    w_dirt *= 1.0 - churn;

    // a dirt road in the rain is a mud road
    let slop = w_dirt * rain * 0.75;
    w_mud += slop;
    w_dirt -= slop;

    // ---- fine ground detail
    let n_fine = vnoise(xz * 17.0);
    let n_patch = fbm(xz * 0.23 + vec2f(31.0, 7.0));
    // wheel tracks (compacted) and the grassy crown between them
    let track = saturate((0.5 - det.g) * 2.0);
    let crown = smoothstep(0.30, 0.52, (det.g - 0.5) * 2.0 + (n_hi - 0.5) * 0.45 + (n_fine - 0.5) * 0.2) * (1.0 - cut);
    let rest = 1.0 - crown * 0.92;
    w_dirt *= rest; w_mud *= rest; w_rock *= rest;
    w_grass = max(w_grass, crown * 0.92);
    // stones work their way up in the tracks
    let stony = track * smoothstep(0.52, 0.8, n_patch + (n_hi - 0.5) * 0.5) * 0.55;
    w_rock += w_dirt * stony;
    w_dirt *= 1.0 - stony;
    // dried, cracked mud wherever the clay has had time to bake and nothing has churned it since
    let untouched = 1.0 - smoothstep(0.006, 0.03, abs(d0));
    let dry_raw = det.r + (n_lo - 0.5) * 0.35 + (n_hi - 0.5) * 0.2 + (n_fine - 0.5) * 0.12;
    let dryk = smoothstep(0.22, 0.5, dry_raw) * untouched * (1.0 - smoothstep(-0.035, 0.0, water_depth)) * (1.0 - rain * 0.9);
    var w_dry = (w_dirt * 0.9 + w_mud) * dryk;
    w_dirt *= 1.0 - dryk * 0.9;
    w_mud *= 1.0 - dryk;
    // leaf litter and moss lie on whatever is not road
    let leafk = smoothstep(0.25, 0.6, det.b + (n_hi - 0.5) * 0.5 + (n_fine - 0.5) * 0.25) * (1.0 - soak);
    var w_leaf = (w_forest * 0.92 + w_grass * 0.7 * (1.0 - crown) + w_dirt * 0.55 + w_dry * 0.3) * leafk;
    w_forest *= 1.0 - leafk * 0.92;
    w_grass *= 1.0 - leafk * 0.7 * (1.0 - crown);
    w_dirt *= 1.0 - leafk * 0.55;
    w_dry *= 1.0 - leafk * 0.3;
    let mossk = smoothstep(0.3, 0.62, det.a + (n_hi - 0.5) * 0.45 + (n_fine - 0.5) * 0.2);
    var w_moss = (w_forest * 0.9 + w_grass * 0.6 * (1.0 - crown) + w_rock * 0.45) * mossk;
    w_forest *= 1.0 - mossk * 0.9;
    w_grass *= 1.0 - mossk * 0.6 * (1.0 - crown);
    w_rock *= 1.0 - mossk * 0.45;

    // ---- sample materials (layers: 1 grass, 2 forest floor, 3 dirt, 4 mud, 5 rock)
    let uv_g = xz / 2.6;
    let uv_f = xz / 3.1;
    let uv_d = xz / 2.9;
    let uv_m = xz / 2.3;
    let uv_r = xz / 3.7;
    var alb = vec3f(0.0);
    var nxy = vec2f(0.0);
    var rough = 0.0;
    var ao = 0.0;
    var wsum = 0.0;
    // height-blended splatting
    if (w_grass > 0.003) {
        let m = smat(1, uv_g, ddx_xz / 2.6, ddy_xz / 2.6);
        let w = w_grass * (0.25 + m.h);
        // meadow grass is not one green: sun-bleached drifts, lush damp patches, clover-dark spots
        let bleach = smoothstep(0.5, 0.78, n_patch + (n_hi - 0.5) * 0.3) * (1.0 - wet);
        let lush = smoothstep(0.42, 0.2, n_patch) * 0.6 + wet * 0.4;
        var galb = mix(m.alb, m.alb * vec3f(1.55, 1.3, 0.72) + vec3f(0.02, 0.012, 0.0), bleach * 0.7);
        galb = mix(galb, galb * vec3f(0.72, 0.95, 0.62), saturate(lush));
        // the crown of the road is tougher, yellower grass
        galb = mix(galb, galb * vec3f(1.05, 0.95, 0.62) * 0.8, crown * 0.8);
        alb += galb * w; nxy += m.nxy * w; rough += m.rough * w; ao += m.ao * w; wsum += w;
    }
    if (w_forest > 0.003) {
        let m = smat(2, uv_f, ddx_xz / 3.1, ddy_xz / 3.1);
        let w = w_forest * (0.25 + m.h);
        alb += m.alb * w; nxy += m.nxy * w; rough += m.rough * w; ao += m.ao * w; wsum += w;
    }
    if (w_dirt > 0.003) {
        let m = smat(3, uv_d, ddx_xz / 2.9, ddy_xz / 2.9);
        let w = w_dirt * (0.3 + m.h);
        // wet dirt is darker and smoother
        // damp stretches come and go along the road; the tracks are packed pale and smooth
        let damp = smoothstep(0.38, 0.14, n_patch) * 0.55;
        let wd = saturate(wet * 0.8 + damp);
        let packed = track * (1.0 - wd);
        var dalb = mix(m.alb, m.alb * vec3f(1.32, 1.27, 1.2), packed * 0.7);
        // the floor of an old rut holds the damp and the fines
        let rutk = smoothstep(0.006, 0.03, sunk);
        dalb *= mix(1.0, 0.8, rutk);
        alb += dalb * (1.0 - 0.45 * wd) * (1.0 - 0.35 * rain) * w; nxy += m.nxy * mix(1.0, 0.55, track) * (1.0 + 1.2 * rain) * w; rough += mix(mix(mix(m.rough, 0.7, packed), 0.42, wd), 0.2, rain * 0.85) * w; ao += m.ao * w; wsum += w;
    }
    if (w_mud > 0.003) {
        let m = smat(4, uv_m, ddx_xz / 2.3, ddy_xz / 2.3);
        let w = w_mud * (0.3 + m.h);
        // freshly cut mud is darker, wetter and glossier
        let fresh = saturate(smoothstep(0.015, 0.09, sunk) + berm * 0.6);
        // patches of lighter, drier clay break up the dark wet mud
        let clay = smoothstep(0.42, 0.7, fbm(xz * 0.31 + vec2f(5.0, 9.0))) * (1.0 - soak) * (1.0 - fresh);
        var malb = m.alb * mix(1.0, 0.6, fresh) * (1.0 - 0.42 * wet);
        malb = mix(malb, m.alb * vec3f(1.7, 1.5, 1.3), clay * 0.7);
        // mud is matte until it is churned or soaked
        var mr = mix(mix(mix(0.62, 0.3, wet) + clay * 0.3, 0.16, soak), 0.12, fresh * (0.4 + 0.6 * wet));
        // in the rain the whole surface is a film of water over rippled clay
        mr = mix(mr, 0.09, rain * 0.9);
        malb *= 1.0 - 0.5 * rain;
        let m2 = smat(4, uv_m * 2.9 + vec2f(0.37, 0.11), ddx_xz / 2.3 * 2.9, ddy_xz / 2.3 * 2.9);
        let mn = (m.nxy * mix(1.3, 1.0, fresh) + m2.nxy * (0.45 + 0.5 * rain)) * (1.15 + 0.7 * rain);
        alb += malb * w; nxy += mn * w; rough += mr * w; ao += m.ao * w; wsum += w;
    }
    if (w_dry > 0.003) {
        let m = smat(30, xz / 2.1, ddx_xz / 2.1, ddy_xz / 2.1);
        let w = w_dry * (0.3 + m.h);
        // a film of damp darkens the plates towards the wet middle of a mud hole
        let dd = wet * 0.25;
        // the edge of the crust is still damp and dark
        let edge = 1.0 - smoothstep(0.45, 0.95, dry_raw);
        alb += m.alb * (1.0 - 0.4 * dd) * mix(1.0, 0.6, edge) * w; nxy += m.nxy * w; rough += mix(m.rough, 0.5, max(dd, edge * 0.7)) * w; ao += m.ao * w; wsum += w;
    }
    if (w_leaf > 0.003) {
        let m = smat(31, xz / 2.4, ddx_xz / 2.4, ddy_xz / 2.4);
        let w = w_leaf * (0.2 + m.h * 1.3);
        alb += m.alb * (1.0 - 0.35 * wet) * w; nxy += m.nxy * w; rough += mix(m.rough, 0.45, wet * 0.6) * w; ao += m.ao * w; wsum += w;
    }
    if (w_moss > 0.003) {
        let m = smat(32, xz / 2.7, ddx_xz / 2.7, ddy_xz / 2.7);
        let w = w_moss * (0.2 + m.h * 1.3);
        alb += m.alb * 0.8 * w; nxy += m.nxy * w; rough += m.rough * w; ao += m.ao * w; wsum += w;
    }
    if (w_rock > 0.003) {
        let m = smat(5, uv_r, ddx_xz / 3.7, ddy_xz / 3.7);
        let w = w_rock * (0.3 + m.h);
        alb += m.alb * (1.0 - 0.35 * wet) * w; nxy += m.nxy * w; rough += mix(mix(m.rough, 0.3, wet * 0.7), 0.14, rain * 0.8) * w; ao += m.ao * w; wsum += w;
    }
    wsum = max(wsum, 1e-4);
    alb /= wsum; nxy /= wsum; rough /= wsum; ao /= wsum;

    // macro colour variation breaks up tiling
    let macro_v = fbm(xz * 0.045) * 0.5 + n_lo * 0.25;
    alb *= 0.72 + 0.62 * macro_v;
    // crests dry out pale, hollows stay dark
    alb *= 1.0 + ridge * 0.16 - cavity * 0.22;
    // under water: silt
    let under = smoothstep(0.0, 0.25, water_depth);
    alb = mix(alb, alb * vec3f(0.55, 0.5, 0.4), under);
    rough = mix(rough, 0.5, under);

    // tangent frame: u along +x, v along +z
    let nd = normalize(vec3f(nxy.x, 0.0, nxy.y) * 0.9 + n_geo * 1.0 - n_geo * dot(n_geo, vec3f(nxy.x, 0.0, nxy.y)) * 0.9);
    // rut shading: narrow grooves get extra occlusion
    let groove = saturate(sunk * 2.2) * 0.45;

    var s: Surf;
    s.albedo = alb;
    s.n = nd;
    s.rough = clamp(rough, 0.08, 1.0);
    s.metal = 0.0;
    s.ao = ao * (1.0 - groove) * (1.0 - cavity * 0.62) * (1.0 + ridge * 0.12);
    s.sky_vis = aux.g;
    s.translucency = 0.0;
    s.clearcoat = 0.0;
    // the vehicle shuts out the sky over the ground beneath it: darkest between the wheels
    {
        let f = normalize(G.lamp_dir[0].xz + vec2f(1e-5));
        let dv = in.wp.xz - G.veh_pos.xz;
        let van = step(0.5, G.veh_wade.z);
        let along = abs(dot(dv, f) + mix(0.35, 0.0, van)) / mix(4.0, 2.4, van);
        let across = abs(dot(dv, vec2f(-f.y, f.x))) / mix(1.45, 1.15, van);
        let under = smoothstep(1.0, 0.55, along) * smoothstep(1.0, 0.5, across) * smoothstep(2.2, 0.4, abs(G.veh_pos.y - in.wp.y));
        s.ao *= 1.0 - 0.6 * under;
        s.sky_vis *= 1.0 - 0.5 * under;
    }
    var col = shade(s, in.wp, in.pos.xy);
    if (i32(G.debug.x) == 9) {
        // wetness: dry = dark, damp = blue, standing water = white
        col = mix(vec3f(0.03, 0.03, 0.04), vec3f(0.1, 0.3, 0.9), wet) + vec3f(0.9) * smoothstep(-0.02, 0.02, water_depth);
        col *= 0.55 / max(G.misc.x, 1e-3);
    }
    return vec4f(col, 1.0);
}

@fragment
fn fs_depth() {
}

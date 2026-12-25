// Instanced static / dynamic meshes: buildings, trees, props, the truck.
struct VIn {
    @location(0) pos: vec3f,
    @location(1) nrm: vec3f,
    @location(2) uv: vec2f,
    @location(3) color: vec4f,
    @location(4) params: vec4<u32>,
    @location(5) m0: vec4f,
    @location(6) m1: vec4f,
    @location(7) m2: vec4f,
    @location(8) tint: vec4f,
    @location(9) extra: vec4f,
};
struct VOut {
    @builtin(position) @invariant pos: vec4f,
    @location(0) wp: vec3f,
    @location(1) n: vec3f,
    @location(2) uv: vec2f,
    @location(3) color: vec4f,
    @location(4) @interpolate(flat) params: vec4<u32>,
    @location(5) tint: vec4f,
    @location(6) lp: vec3f,
    @location(7) @interpolate(flat) fade: vec4f,   // x = fade, y = dither pattern, z = mud wetness, w = dirt pattern
    @location(8) dry: f32,                         // 1 inside the truck's cab: no rain, no road dirt
};

const M_METAL: u32 = 1u;
const M_PAINT: u32 = 2u;
const M_GLASS: u32 = 3u;
const M_EMISSIVE: u32 = 4u;
const M_FOLIAGE: u32 = 5u;
const M_RUBBER: u32 = 6u;
const M_LAMP_HEAD: u32 = 7u;
const M_LAMP_TAIL: u32 = 8u;
const M_ROOM: u32 = 9u;
const M_STREET: u32 = 10u;

@vertex
fn vs(v: VIn) -> VOut {
    var o: VOut;
    let p = vec4f(v.pos, 1.0);
    var wp = vec3f(dot(v.m0, p), dot(v.m1, p), dot(v.m2, p));
    let n = normalize(vec3f(dot(v.m0.xyz, v.nrm), dot(v.m1.xyz, v.nrm), dot(v.m2.xyz, v.nrm)));
    let wgt = f32(v.params.z) / 255.0;
    if (v.params.z > 0u) {
        let t = G.wind.w;
        let dir = vec3f(G.wind.x, 0.0, G.wind.y);
        let origin = vec3f(v.m0.w, v.m1.w, v.m2.w);
        let ph = dot(origin.xz, vec2f(0.37, 0.23)) + v.tint.a * 6.283;
        let hgt = max(wp.y - origin.y, 0.0);
        let gust = 0.6 + 0.4 * sin(t * 0.31 + origin.x * 0.05 + origin.z * 0.04);
        let sway = (sin(t * 1.15 + ph) * 0.65 + sin(t * 2.4 + ph * 1.7) * 0.35) * G.wind.z * gust * 0.0016 * hgt * hgt;
        let fl = (sin(t * 3.3 + wp.x * 1.1 + wp.y * 1.7 + wp.z * 0.9 + ph) + 0.5 * sin(t * 7.1 + wp.x * 2.3 + wp.z * 3.1)) * wgt * G.wind.z * gust * 0.045;
        wp += dir * (sway + fl) + vec3f(0.0, fl * 0.4, 0.0);
    }
    o.wp = wp;
    o.n = n;
    if (v.params.y == M_FOLIAGE) {
        // a crown is lit as one rounded mass, not card by card: lean every normal towards the
        // direction out from the trunk (and up, towards the top of the tree)
        let origin = vec3f(v.m0.w, v.m1.w, v.m2.w);
        let out = vec3f(wp.x - origin.x, max(wp.y - origin.y, 0.0) * 0.22 + 0.35, wp.z - origin.z);
        o.n = normalize(mix(n, normalize(out), 0.22));
    }
    o.uv = v.uv;
    o.color = v.color;
    o.params = v.params;
    o.tint = v.tint;
    o.lp = v.pos;
    o.fade = v.extra;
    // (the cabin of a closed car is drawn as a model of its own)
    o.dry = select(0.0, 1.0, v.extra.w < -0.5);
    if (v.extra.w > 0.5 && v.extra.w < 1.5 && G.veh_wade.z < 0.5) {
        // (the truck only) under the cab's roof and behind its glass nothing gets wet: everything well inside the cab's
        // box, and at its walls whatever faces inwards
        let c = vec3f(0.48, 1.47, 0.0);
        let q = abs(v.pos - c) / vec3f(0.86, 0.9, 1.04);
        let inbox = max(q.x, max(q.y, q.z));
        o.dry = step(inbox, 1.0) * max(step(inbox, 0.93), step(0.0, dot(v.nrm, c - v.pos)));
    }
    o.pos = P.view_proj * vec4f(wp, 1.0);
    return o;
}

fn cutout_alpha(in: VOut) -> f32 {
    let a = textureSample(tex_albedo, samp_repeat, in.uv, i32(in.params.x)).a;
    // keep coverage at distance: sharpen around the threshold
    return saturate((a - 0.42) / clamp(fwidth(a), 0.02, 0.2) + 0.5);
}

// Foliage dissolves with fine per-pixel noise: during LOD cross-fades, at its draw distance,
// and when it is right in front of the lens.
// The fade thins the coverage of each pixel (through the multisample mask) rather than punching
// whole pixels out, so a fading crown looks sparser, not stippled.
fn faded_alpha(in: VOut) -> f32 {
    let a = cutout_alpha(in);
    // leaves right in front of the lens thin out so that a bush never hides the truck
    var f = in.fade.x * smoothstep(1.4, 3.0, distance(G.cam_pos.xyz, in.wp));
    // ... and a clear tunnel is kept through any foliage between the camera and the truck
    let cv = G.veh_pos.xyz + vec3f(0.0, 1.1, 0.0) - G.cam_pos.xyz;
    let cl = dot(cv, cv);
    if (cl > 16.0 && cl < 900.0) {
        let t = dot(in.wp - G.cam_pos.xyz, cv) / cl;
        let off = distance(in.wp, G.cam_pos.xyz + cv * saturate(t));
        let between = smoothstep(0.0, 0.08, t) * (1.0 - smoothstep(0.8, 0.97, t));
        // (a narrow edge: what is in the way is gone, what is not stays solid - no ghost trees)
        f *= mix(1.0, smoothstep(1.7, 2.5, off), between);
    }
    if (f >= 0.999) { return a; }
    var d = ign(in.pos.xy);
    if (in.fade.y > 0.5) { d = 1.0 - d; }
    return a * saturate(f + (d - 0.5) * 0.26);
}

// Value noise shows its square lattice when it is thresholded into patches. Two turned, offset octaves
// of it do not: for rust, chips and stains that must not look like pixels.
fn onoise(p: vec2f) -> f32 {
    let a = vec2f(p.x * 0.8 - p.y * 0.6, p.x * 0.6 + p.y * 0.8);
    let b = vec2f(p.x * 0.28 + p.y * 0.96, -p.x * 0.96 + p.y * 0.28) * 2.1 + 17.3;
    let c = vec2f(p.x * 0.95 + p.y * 0.3, -p.x * 0.3 + p.y * 0.95) * 4.3 - 9.1;
    return vnoise(a) * 0.5 + vnoise(b) * 0.32 + vnoise(c) * 0.18;
}

// Screen-door fade for opaque parts (trunks, props). Two overlapping LODs use complementary patterns.
fn fade_discard(in: VOut) -> bool {
    if (in.fade.x >= 0.999) { return false; }
    var d = ign(in.pos.xy);
    if (in.fade.y > 0.5) { d = 1.0 - d; }
    return d >= in.fade.x;
}

@fragment
fn fs_depth_cutout(in: VOut) -> @location(0) vec4f {
    let a = faded_alpha(in);
    if (a < 0.08) { discard; }
    return vec4f(0.0, 0.0, 0.0, a);
}

@fragment
fn fs_shadow_cutout(in: VOut) {
    let a = textureSample(tex_albedo, samp_repeat, in.uv, i32(in.params.x)).a;
    if (a < 0.4) { discard; }
}

// The town's asphalt lies as a skin over the ground: uv = metres along and across the street / 4.04,
// color.a = how whole the surface is there (it frays at the edges and where the street gives out).
fn street_gone(in: VOut) -> bool {
    let m = in.uv * 4.04;
    let grit = textureSampleLevel(tex_albedo, samp_repeat, in.uv * 2.3, 43, 1.0).a;
    // holes are cut in the ground itself: where it has gone down, there is no asphalt left
    if (deform_at(in.wp.xz, 0.0) < -0.0105 - (grit - 0.5) * 0.004) { return true; }
    let c = in.color.a;
    if (c > 0.995) { return false; }
    let n = vnoise(m * 0.55) * 0.5 + vnoise(m * 1.9 + 7.3) * 0.3 + grit * 0.2;
    return c + (n - 0.5) * 0.95 < 0.5;
}

// Lettering (layer 54) is sprayed, bolted or stuck on: where the sheet is empty there is nothing.
fn decal_gone(in: VOut) -> bool {
    if (in.params.x != 54u) { return false; }
    let w = max(length(dpdx(in.uv)), length(dpdy(in.uv))) * 1024.0;
    return textureSampleLevel(tex_albedo, samp_repeat, in.uv, 54, clamp(log2(max(w, 1.0)), 0.0, 6.0)).a < 0.45;
}

@fragment
fn fs_depth(in: VOut) -> @location(0) vec4f {
    if (fade_discard(in)) { discard; }
    if (in.params.y == M_STREET && street_gone(in)) { discard; }
    if (decal_gone(in)) { discard; }
    return vec4f(0.0, 0.0, 0.0, 1.0);
}

fn shade_mesh(in: VOut, front: bool, alpha: f32) -> vec4f {
    let layer = i32(in.params.x);
    let model = in.params.y;
    var tex = textureSample(tex_albedo, samp_repeat, in.uv, layer);
    var nt = textureSample(tex_normal, samp_repeat, in.uv, layer);
    let uvx = dpdx(in.uv);
    let uvy = dpdy(in.uv);
    var vcol = in.color;
    if (model == M_STREET) {
        // ---- old asphalt, in metres along (x) and across (y) the street
        let m = in.uv * 4.04;
        let edge = in.color.r;
        let vdist_s = distance(G.cam_pos.xyz, in.wp);
        let dfm = deform_at(in.wp.xz, 0.0);
        let old = textureSample(tex_albedo, samp_repeat, m / 3.0 + vec2f(0.37, 0.11), 43);
        let old_n = textureSample(tex_normal, samp_repeat, m / 3.0 + vec2f(0.37, 0.11), 43);
        // patches: every few metres a rectangle of newer, darker asphalt with a tar seam round it
        let cs = vec2f(5.3, 2.2);
        let cell = floor(m / cs);
        let h = hash22(cell + 3.7);
        let pc = (cell + 0.5 + (h - 0.5) * 0.4) * cs;
        let ph = vec2f(0.7 + 1.7 * h.x, 0.45 + 0.55 * h.y);
        let pq = abs(m - pc) - ph;
        let sdp = length(max(pq, vec2f(0.0))) + min(max(pq.x, pq.y), 0.0) + (vnoise(m * 4.0) - 0.5) * 0.1 + (vnoise(m * 0.9 + 4.0) - 0.5) * 0.22;
        let has = step(0.6, hash12(cell + 11.1));
        // ... and long strips where a trench was dug along the street and filled in
        let trench = step(0.55, vnoise(vec2f(m.x * 0.035, 3.0))) * (1.0 - smoothstep(0.0, 0.04, abs(m.y - 1.45 + (vnoise(vec2f(m.x * 0.3, 9.0)) - 0.5) * 0.12) - 0.55));
        let patchk = max(has * (1.0 - smoothstep(-0.02, 0.02, sdp)), trench);
        let seam = has * (1.0 - smoothstep(0.004, 0.022, abs(sdp))) * smoothstep(0.35, 0.6, vnoise(m * 2.3 + 7.0)) * 0.6;
        var alb = mix(tex.rgb, old.rgb * 1.12, patchk * 0.7);
        var nn = mix(nt, old_n, patchk);
        // decades of oil, tar and weather
        alb *= (0.72 + 0.52 * fbm(m * 0.13 + 3.0)) * 0.52;
        // the wheel paths are polished pale
        let wpath = exp(-pow((abs(m.y) - 1.35) / 0.5, 2.0));
        alb *= 1.0 + 0.1 * wpath;
        // cracks: long wandering ones, and stretches crazed like a dried river bed. Each is the zero line of a
        // noise field; dividing by the slope of the field gives its distance in metres, so the crack keeps one width
        let mw = max(length(dpdx(m)) + length(dpdy(m)), 1e-5);
        // (the lines are shaken, so that they break like a crack and do not flow like a pen)
        let mj = m + (vec2f(vnoise(m * 6.3 + 3.0), vnoise(m * 6.3 + 19.0)) - 0.5) * 0.3 + (vec2f(vnoise(m * 23.0), vnoise(m * 23.0 + 7.0)) - 0.5) * 0.07;
        let f1 = fbm(mj * 0.3 + 11.0) - 0.5;
        let f2 = vnoise(mj * 1.3 + 1.7) - 0.5;
        let d1 = abs(f1) / max((abs(dpdx(f1)) + abs(dpdy(f1))) / mw, 0.06);
        let d2 = abs(f2) / max((abs(dpdx(f2)) + abs(dpdy(f2))) / mw, 0.25);
        let cw = 0.004 + mw * 0.6;
        let zone = smoothstep(0.6, 0.76, vnoise(m * 0.13 + 5.0) + edge * 0.15);
        let c1 = (1.0 - smoothstep(cw, cw * 2.4 + 0.006, d1)) * smoothstep(0.38, 0.55, vnoise(m * 0.4 + 2.0));
        let c2 = (1.0 - smoothstep(cw * 0.6, cw * 1.8 + 0.004, d2)) * zone * smoothstep(0.3, 0.5, vnoise(m * 1.9 + 8.0));
        let crack = saturate(max(c1, c2) * (0.35 + 0.75 * tex.a)) * (1.0 - patchk * 0.8) * (1.0 - smoothstep(25.0, 60.0, vdist_s));
        alb = mix(alb, alb * 0.4, crack * 0.75);
        alb = mix(alb, vec3f(0.012, 0.012, 0.014), seam * 0.9);
        // broken up round the holes: paler, the stone of the bed showing
        let rim = smoothstep(-0.0005, -0.004, dfm);
        let stone = textureSample(tex_albedo, samp_repeat, in.wp.xz / 3.7, 5).rgb;
        alb = mix(alb, stone * 0.9, rim * 0.6);
        // sand washed to the edges
        let sandk = smoothstep(0.35, 1.0, edge + (vnoise(m * 1.3) - 0.5) * 0.5 + (tex.a - 0.5) * 0.3);
        let sand = textureSample(tex_albedo, samp_repeat, in.wp.xz / 2.9, 3).rgb;
        alb = mix(alb, sand * 1.15, sandk * 0.75);
        // what is left of the centre line
        let dash = step(fract(m.x / 9.0), 0.36) * (1.0 - smoothstep(0.05, 0.075, abs(m.y))) * in.color.g;
        let worn = smoothstep(0.4, 0.62, vnoise(m * vec2f(1.1, 9.0)) * 0.6 + tex.a * 0.5 - crack) * (1.0 - patchk);
        alb = mix(alb, vec3f(0.6, 0.6, 0.56), dash * worn * 0.6);
        tex = vec4f(alb, tex.a);
        nt = vec4f(nn.xy, mix(mix(nn.b * (1.0 - 0.12 * wpath), 0.22, seam), 0.92, max(sandk * 0.8, rim * 0.6)), nn.a * (1.0 - 0.5 * crack) * (1.0 - 0.3 * rim));
        vcol = vec4f(1.0);
    }
    var albedo = tex.rgb * vcol.rgb * in.tint.rgb;
    var n = normalize(in.n);
    // whichever way a face was wound, it is lit from the side it is seen from
    if (model != M_FOLIAGE && dot(n, G.cam_pos.xyz - in.wp) < 0.0) { n = -n; }
    var rough = nt.b;
    if (in.params.w > 0u) { rough = f32(in.params.w) / 255.0; }

    // normal mapping with a derivative-based tangent frame
    let v_ws = normalize(G.cam_pos.xyz - in.wp);
    if (model != M_FOLIAGE && model != M_GLASS) {
        let dp1 = dpdx(in.wp);
        let dp2 = dpdy(in.wp);
        let duv1 = dpdx(in.uv);
        let duv2 = dpdy(in.uv);
        let dp2perp = cross(dp2, n);
        let dp1perp = cross(n, dp1);
        let t = dp2perp * duv1.x + dp1perp * duv2.x;
        let b = dp2perp * duv1.y + dp1perp * duv2.y;
        let invmax = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-12));
        let nxy = nt.xy * 2.0 - 1.0;
        n = normalize(n + (t * nxy.x + b * nxy.y) * invmax * 0.9);
    }

    var s: Surf;
    s.metal = 0.0;
    s.translucency = 0.0;
    s.clearcoat = 0.0;
    s.ao = vcol.a * nt.a;
    var emissive = vec3f(0.0);
    let uvw = world_uv(in.wp.xz);
    let aux = textureSampleLevel(aux_tex, samp_clamp, uvw, 0.0);
    s.sky_vis = aux.g;
    let vdist_m = distance(G.cam_pos.xyz, in.wp);
    if (model == M_METAL) {
        s.metal = 1.0;
        if (rough < 0.11 && rough > 0.03 && in.fade.w > 0.5 && G.veh_wade.z < 1.5) {
            // plating that has seen years of washing with a dirty rag: fine scratches all one way, a little
            // pitting, bloom in the hollows. Still a mirror, but one with a history.
            let q = in.lp * 90.0;
            let hair = vnoise(vec2f(q.x * 0.25 + q.z * 0.15, q.y * 24.0 + q.z * 19.0));
            let pit = smoothstep(0.78, 0.9, vnoise(in.lp.xy * 310.0 + in.lp.zz * 270.0));
            let cloud = fbm(in.lp.xy * 6.0 + in.lp.zz * 5.0);
            rough = clamp(rough + (hair - 0.5) * 0.016 + smoothstep(0.55, 0.85, cloud) * 0.02, 0.045, 0.105);
            albedo = albedo * (1.0 - 0.12 * pit) * mix(vec3f(1.0), vec3f(0.93, 0.9, 0.84), smoothstep(0.5, 0.8, cloud) * 0.5);
        }
    } else if (model == M_PAINT) {
        s.clearcoat = 0.55;
    } else if (model == M_GLASS) {
        albedo = vec3f(0.012, 0.016, 0.018);
        rough = 0.04;
        s.clearcoat = 1.0;
        // when it gets dark some windows glow warm
        let dark = 1.0 - saturate(luma(G.sun_color.rgb) / 2.5);
        let lit = step(0.35, hash12(floor(in.wp.xz * 0.45)));
        emissive = vec3f(1.0, 0.55, 0.22) * dark * lit * 3.0;
    } else if (model == M_FOLIAGE) {
        s.translucency = 1.0;
        // a leaf has a waxy sheen, but nothing like a mirror
        rough = max(rough, 0.55);
        // a crown is not one colour: whole boughs differ, and so does every spray of leaves
        let bough = vnoise(in.wp.xz * 0.45 + in.wp.yy * 0.6);
        let spray = vnoise(in.wp.xy * 3.1 + in.wp.zz * 2.7);
        let hue = mix(vec3f(0.9, 0.98, 0.9), vec3f(1.07, 1.02, 0.85), smoothstep(0.25, 0.8, bough * 0.65 + spray * 0.35));
        albedo *= hue * (0.84 + 0.16 * spray);
        // duller under cloud and when wet
        albedo = mix(vec3f(luma(albedo)), albedo, 0.94 - 0.16 * G.weather.w);
        rough = mix(rough, 0.3, G.weather.y * 0.6);
        // baked into the model: how much sky this part of the crown sees through the rest of it.
        // The inside of a crown is dark, and not only in its ambient light: the shadow maps cannot
        // resolve leaf on leaf, so the same term stands in for it
        let depth = in.color.a;
        s.ao = mix(0.05, 1.0, depth * depth) * mix(0.75, 1.0, nt.a);
        albedo *= mix(0.5, 1.0, depth);
        // every leaf faces its own way: break up the flat shading of the card
        let lf = vec3f(vnoise(in.uv * 46.0) - 0.5, vnoise(in.uv * 46.0 + 31.0) - 0.5, vnoise(in.uv * 46.0 + 67.0) - 0.5);
        n = normalize(n + lf * 0.35);
        // taller parts of the crown see more sky
        let hgt = in.wp.y - base_height(in.wp.xz);
        s.sky_vis = mix(s.sky_vis, 1.0, saturate(hgt / 14.0));
    } else if (model == M_ROOM) {
        // indoors: no sky, a little daylight through the window; lamplight when it gets dark
        let dark = 1.0 - saturate(luma(G.sun_color.rgb) / 2.5);
        var lit = step(0.3, hash12(floor(in.wp.xz * 0.2) + floor(in.lp.xz * 0.4)));
        if (in.color.a < 0.99) {
            // the town's rooms carry a number each: every window of a block is lit or dark on its own
            let id = floor(in.color.a * 255.0 + 0.5);
            lit = step(0.45, hash12(vec2f(id * 1.37 + 0.5, dot(in.tint.rgb, vec3f(57.0, 113.0, 271.0)))));
            s.ao = nt.a;
        }
        // (a lamp under a shade: the whole room glows, bright enough to be seen from the street)
        // every window its own lamp: bare bulb yellow, orange shade, now and then the blue of a television;
        // curtains hang in folds and the light is strongest low down, where the lamp stands
        let wid = floor(in.wp.xz * 0.2) + floor(in.lp.xz * 0.4);
        let hue = hash12(wid + 7.3);
        var lampc = mix(vec3f(1.0, 0.56, 0.24), vec3f(1.0, 0.8, 0.5), smoothstep(0.2, 0.8, hue));
        if (hue > 0.9) { lampc = vec3f(0.45, 0.62, 1.0) * (0.75 + 0.25 * sin(G.cam_pos.w * 9.0 + hue * 40.0) * sin(G.cam_pos.w * 2.3)); }
        let folds = 0.84 + 0.16 * sin((in.wp.x + in.wp.z) * 46.0 + sin(in.wp.y * 3.0) * 1.5);
        let pool = 0.55 + 0.45 * saturate(1.0 - fract(in.wp.y * 0.6 + hue));
        emissive = (min(albedo, vec3f(0.3)) * 1.6 + vec3f(0.12)) * lampc * dark * lit * 1.7 * folds * pool;
        // somebody is at home: now and then a figure crosses between the lamp and the window
        {
            let who = hash12(wid + 3.1);
            let alongw = in.wp.x + in.wp.z;
            let tt = G.cam_pos.w * (0.05 + 0.05 * who) + who * 40.0;
            let home = step(0.45, fract(tt * 0.31 + who * 7.0));
            let xp = (floor(alongw / 3.2) + 0.5) * 3.2 + sin(tt * 6.283) * 1.3;
            let body = smoothstep(0.34, 0.16, abs(alongw - xp)) * home;
            emissive *= 1.0 - 0.8 * body;
        }
        // by day the window lights the room: brightest near the glass, and a net curtain glows with it
        emissive += albedo * (G.amb_sky.rgb * 0.1 + G.amb_horizon.rgb * 0.1 + G.sun_color.rgb * 0.008);
        s.ao *= 0.55;
    } else if (model == M_RUBBER) {
        rough = max(rough, 0.75);
        if (in.fade.w > 1.5) {
            // a tyre that has stood in the sun and run on gravel: never black. The rubber has greyed and
            // browned, the sidewalls are crazed with fine cracks along the lines they flex on, the moulding
            // lines still show, the lug edges are scuffed pale and chipped.
            let r = length(in.lp.xy);
            let ang = atan2(in.lp.y, in.lp.x);
            let side = 1.0 - smoothstep(0.5, 0.56, r);
            let tone = fbm(vec2f(ang * 2.6, r * 8.0) + in.lp.zz * 1.5);
            let grey = mix(vec3f(0.042, 0.042, 0.043), vec3f(0.105, 0.096, 0.082), smoothstep(0.25, 0.8, tone));
            albedo = grey * (0.75 + 12.0 * luma(albedo));
            // crazing: two families of hairline cracks, densest where the wall bulges
            let flexz = smoothstep(0.34, 0.44, r) * (1.0 - smoothstep(0.5, 0.55, r));
            let c1 = abs(onoise(vec2f(ang * 26.0, r * 150.0)) - 0.5);
            let c2 = abs(onoise(vec2f(ang * 70.0 + 5.0, r * 55.0)) - 0.5);
            let patchy = smoothstep(0.35, 0.65, fbm(vec2f(ang * 1.7, r * 3.0) + 9.0));
            let crack = saturate(smoothstep(0.022, 0.0, c1) + smoothstep(0.016, 0.0, c2) * 0.8) * flexz * patchy * (1.0 - smoothstep(6.0, 16.0, vdist_m));
            albedo *= 1.0 - 0.7 * crack;
            s.ao *= 1.0 - 0.5 * crack;
            // moulding lines round the wall, finer than the eye resolves from far off
            let ph = r * 700.0;
            let ring = sin(ph) * (1.0 - smoothstep(0.8, 2.2, fwidth(ph))) * side;
            let hr = ring * 0.0005;
            let sx = dpdx(in.wp);
            let sy = dpdy(in.wp);
            let r1 = cross(sy, n);
            let r2 = cross(n, sx);
            let det = dot(sx, r1);
            n = normalize(abs(det) * n - sign(det) * (dpdx(hr) * r1 + dpdy(hr) * r2));
            // brown bloom in the hollows of the wall, dust that will not wash out
            let hollow = smoothstep(0.55, 0.3, tone) * side;
            albedo = mix(albedo, vec3f(0.085, 0.066, 0.045), hollow * 0.35);
            // the tread: lug edges rubbed pale, the faces polished by the road
            let curv = length(fwidth(normalize(in.n))) / max(length(fwidth(in.wp)), 1e-5);
            let lug_edge = smoothstep(14.0, 44.0, curv) * (1.0 - side);
            albedo = mix(albedo, vec3f(0.17, 0.16, 0.15), lug_edge * 0.6 * (0.5 + 0.5 * onoise(in.lp.xy * 90.0 + in.lp.zz * 70.0)));
            let face = smoothstep(0.615, 0.635, r);
            rough = mix(0.9, 0.66, face * (0.5 + 0.5 * tone));
            rough = mix(rough, 0.95, crack);
        }
    } else if (model == M_EMISSIVE) {
        emissive = albedo * 6.0;
        if (in.params.w == 254u) {
            // a screen in the Mazda: a picture of its own
            emissive = textureSampleGrad(screen_tex, samp_repeat, in.uv, uvx, uvy).rgb * 1.32;
        }
        if (in.params.w == 255u) {
            // a street lamp's bulb: dead glass by day, the brightest thing in the street after dark
            rough = 0.2;
            emissive = vec3f(1.0, 0.78, 0.5) * 60.0 * (1.0 - smoothstep(0.08, 0.6, luma(G.sun_color.rgb)));
        }
    } else if (model == M_LAMP_HEAD && in.fade.w > 0.5) {
        // the silvered bowl behind a lamp's glass: a tarnished mirror by day, white-hot when lit
        let tarnish = fbm(in.lp.zy * 60.0 + in.lp.xx * 40.0);
        albedo = vec3f(0.86, 0.86, 0.84) * (0.8 + 0.2 * tarnish);
        s.metal = 1.0;
        rough = 0.1 + 0.14 * smoothstep(0.45, 0.8, tarnish);
        emissive = vec3f(1.0, 0.86, 0.62) * G.veh_pos.w * 1.15;
    } else if (model == M_LAMP_HEAD) {
        // a fluted lens over a silvered bowl: grey glass when off, a hot centre when lit
        let rr = length(in.uv - floor(in.uv) - 0.5);
        // (the flutes fade out before they get finer than the pixels and turn to moire)
        let fph = (in.lp.z + in.lp.y * 0.3) * 190.0;
        let flute = sin(fph) * (1.0 - smoothstep(0.9, 2.4, fwidth(fph)));
        n = normalize(n + vec3f(0.0, 0.0, flute * 0.07));
        // glass over a silvered bowl: bright towards the bulb in the middle, darker to the rim
        albedo = mix(vec3f(0.3, 0.31, 0.31), vec3f(0.4), 0.5 + 0.5 * flute) * mix(1.25, 0.7, smoothstep(0.05, 0.5, rr));
        emissive = vec3f(1.0, 0.86, 0.62) * G.veh_pos.w * (0.55 + 0.45 * flute);
        s.metal = 0.6;
        rough = 0.12;
        s.clearcoat = 1.0;
    } else if (model == M_LAMP_TAIL) {
        emissive = albedo * vec3f(1.0, 0.5, 0.5) * (0.02 + G.misc.y * 3.5 + G.veh_pos.w * 0.06);
        rough = 0.15;
        s.clearcoat = 1.0;
    }
    if (model != M_FOLIAGE) {
        let hgt = in.wp.y - base_height(in.wp.xz);
        s.sky_vis = mix(s.sky_vis, 1.0, saturate(hgt / 14.0));
    }

    // stone left out in a forest: lichen on the faces, moss and grass litter settling on top
    if (layer == 35 || layer == 36) {
        let q = in.wp * 0.9;
        let ln = fbm(q.xy * 2.3 + q.zz * 1.9);
        let lichen = smoothstep(0.52, 0.68, ln) * 0.5;
        albedo = mix(albedo, vec3f(0.42, 0.44, 0.33), lichen);
        let up = smoothstep(0.45, 0.85, n.y + (vnoise(in.wp.xz * 2.7) - 0.5) * 0.5);
        let mtex = textureSampleLevel(tex_albedo, samp_repeat, in.wp.xz * 0.37, 32, 0.0).rgb;
        let moss = up * smoothstep(0.3, 0.6, fbm(in.wp.xz * 0.8 + in.wp.yy)) * mix(0.55, 1.0, 1.0 - s.sky_vis);
        albedo = mix(albedo, mtex * 0.9, moss * 0.85);
        rough = mix(rough, 0.95, moss);
        // dark and damp where the stone meets the ground
        let foot = 1.0 - smoothstep(0.0, 0.35, in.wp.y - base_height(in.wp.xz));
        albedo *= 1.0 - 0.45 * foot;
        s.ao *= 1.0 - 0.4 * foot;
    }

    // a tin roof after thirty winters: rust creeping up from the eaves and round the nail lines, dark
    // streaks down the fall of the roof, moss where it stays damp. No two sheets alike.
    if (layer == 17 && vdist_m < 160.0) {
        let q = in.wp;
        let sheet = hash12(floor(vec2f(q.x + q.z, 0.0) * 0.9) + floor(in.uv.xx * 1.1));
        let blot = fbm(q.xz * 0.55 + q.yy * 0.9 + sheet * 7.0);
        let fine = vnoise(q.xz * 9.0 + q.yy * 7.0);
        let eave = 1.0 - smoothstep(0.0, 1.6, q.y - base_height(q.xz) - 2.4);
        let rustk = smoothstep(0.5, 0.72, blot * 0.7 + fine * 0.2 + eave * 0.25 + sheet * 0.18);
        let streak = smoothstep(0.55, 0.9, vnoise(vec2f((q.x + q.z) * 7.0, q.y * 0.7))) * 0.35;
        albedo *= mix(vec3f(0.78, 0.8, 0.84), vec3f(1.06, 1.02, 0.96), sheet) * (1.0 - streak);
        albedo = mix(albedo, vec3f(0.3, 0.14, 0.06) * (0.6 + 0.8 * fine), rustk * 0.85);
        let mossk = smoothstep(0.6, 0.8, fbm(q.xz * 1.3 + 31.0) + (1.0 - s.sky_vis) * 0.35) * smoothstep(0.2, 0.9, n.y);
        albedo = mix(albedo, vec3f(0.11, 0.15, 0.05), mossk * 0.7);
        rough = mix(rough, 0.9, saturate(rustk + mossk));
        s.metal *= 1.0 - saturate(rustk + mossk);
    }

    // the town's walls: no two stretches one shade, dark streaks down them, damp and green at the foot
    if (layer >= 46 && layer <= 50 && vdist_m < 240.0) {
        let q = in.wp;
        let hgt = q.y - base_height(q.xz);
        let along = q.x + q.z;
        let wall = step(abs(normalize(in.n).y), 0.5);
        let blot = onoise(vec2f(along * 0.19, q.y * 0.26) + 5.0);
        if (layer == 50) {
            // cast panels: the photograph's white scratches are far too loud for a wall seen whole
            albedo = mix(albedo, vec3f(0.4, 0.385, 0.35), 0.5);
            // every panel came out of its own mould a slightly different grey
            albedo *= 0.94 + 0.12 * hash12(floor(vec2f(along / 3.2, q.y / 2.8)));
        }
        if (layer == 46 || layer == 47) {
            // fired brick weathers towards brown: less orange, darker under the eaves
            albedo = mix(vec3f(luma(albedo)), albedo, 0.72) * 0.84;
        }
        if (layer == 48 || layer == 49) {
            // limewash and plaster fade: what was ochre is the colour of old paper now
            albedo = mix(vec3f(luma(albedo)), albedo, 0.5) * vec3f(0.9, 0.88, 0.8);
            // (and its scars are shallow: the photograph's deep holes would repeat like a pattern)
            albedo = mix(albedo, vec3f(0.36, 0.34, 0.29), 0.35);
        }
        // (a wall is never one tone from end to end: whole bays are darker with damp or paler with sun)
        albedo *= 0.9 + 0.2 * onoise(vec2f(along * 0.05, q.y * 0.07) + 31.0);
        albedo *= 0.86 + 0.28 * blot;
        let streak = smoothstep(0.55, 0.95, onoise(vec2f(along * 4.1, q.y * 0.26)) * 0.8 + blot * 0.35) * wall;
        albedo *= 1.0 - 0.3 * streak;
        let foot = (1.0 - smoothstep(0.1, 1.5, hgt + (vnoise(vec2f(along * 1.7, 3.0)) - 0.5) * 0.9)) * wall;
        albedo = mix(albedo, albedo * vec3f(0.5, 0.52, 0.42), foot * 0.75);
        rough = mix(rough, 0.95, foot * 0.5);
        s.ao *= 1.0 - 0.25 * foot;
    }
    // asbestos slate: grey lichen, yellow lichen, moss in the valleys of the waves, every sheet its own grey
    if (layer == 51 && vdist_m < 220.0) {
        let q = in.wp;
        let blot = onoise(q.xz * 0.4 + q.yy * 0.6);
        albedo *= 0.9 + 0.18 * blot;
        // moss gathers along the eaves and in the valleys, in soft drifts
        let mossk = smoothstep(0.6, 0.85, onoise(q.xz * 0.8 + q.yy * 0.7 + 31.0)) * smoothstep(0.15, 0.6, n.y);
        albedo = mix(albedo, vec3f(0.14, 0.17, 0.07), mossk * 0.3);
        let lich = smoothstep(0.66, 0.8, onoise(q.xz * 2.6 + q.yy * 1.9)) * (1.0 - mossk);
        albedo = mix(albedo, vec3f(0.46, 0.42, 0.24), lich * 0.14);
        rough = mix(rough, 0.96, mossk);
    }

    // bark near the ground: moss climbs the foot of the trunk, higher on the damp side
    if (layer >= 6 && layer <= 8 && model == 0u && distance(G.cam_pos.xyz, in.wp) < 55.0 && in.wp.y - base_height(in.wp.xz) < 4.5) {
        let hgt = in.wp.y - base_height(in.wp.xz);
        let side = dot(normalize(n.xz + vec2f(1e-4)), vec2f(0.3, 0.95)) * 0.5 + 0.5;
        let mn = fbm(vec2f(in.wp.x + in.wp.z, in.wp.y * 1.6) * 2.1);
        let reach = 0.25 + 1.3 * side * mn + 0.5 * (1.0 - s.sky_vis);
        let mossk = (1.0 - smoothstep(reach * 0.25, reach, hgt)) * smoothstep(0.28, 0.5, mn + side * 0.25);
        let mtex = textureSampleLevel(tex_albedo, samp_repeat, vec2f(in.wp.x + in.wp.z, in.wp.y) * 0.9, 32, 0.0).rgb;
        albedo = mix(albedo, mtex * 0.8, mossk * 0.85);
        rough = mix(rough, 0.96, mossk);
        // grey-green lichen dusts the shaded side further up
        let lich = smoothstep(0.55, 0.72, fbm(vec2f(in.wp.x - in.wp.z, in.wp.y * 0.7) * 3.7)) * side * (1.0 - mossk) * 0.45 * (1.0 - smoothstep(3.0, 4.5, hgt));
        albedo = mix(albedo, vec3f(0.4, 0.44, 0.36), lich);
        // where trunk meets soil it is dark
        let foot = 1.0 - smoothstep(0.0, 0.3, hgt);
        albedo *= 1.0 - 0.4 * foot;
        s.ao *= 1.0 - 0.35 * foot;
    }

    // a working truck's paint: sun-faded on top, chipped to primer and rust along edges and sills
    if (in.fade.w > 0.5 && in.fade.w < 1.5 && model == M_PAINT && vdist_m < 45.0 && G.veh_wade.z < 1.5) {
        let q = in.lp;
        let vanf = step(0.5, G.veh_wade.z);
        // (the van sits lower: its rust keeps to the sills and the arches)
        let low = 1.0 - smoothstep(mix(0.45, -0.1, vanf), mix(1.25, 0.32, vanf), q.y);
        // curvature of the surface in 1/m: high on the rounded edges of panels
        let curv = length(fwidth(normalize(in.n))) / max(length(fwidth(in.wp)), 1e-5);
        let edge = smoothstep(9.0, 34.0, curv);
        let blot = fbm(q.xy * 5.0 + q.zz * 4.3 + vec2f(3.1, 7.7));
        let fine = onoise(q.xy * 31.0 + q.zz * 27.0);
        let grain = onoise(q.xy * 140.0 + q.zz * 120.0);
        // ---- the colour itself. Thirty summers have chalked everything that faces the sky: the pigment
        // goes before the lightness does, so the tops are pale and milky and the flanks keep their depth.
        // No two panels have aged alike, and rain has drawn the chalk down the sides in faint runs.
        let upf = smoothstep(0.1, 0.85, n.y);
        let cloud = fbm(q.xz * 1.6 + q.yy * 1.1 + 4.0);
        let chalk = saturate(upf * (0.5 + 0.7 * cloud) + 0.22 * smoothstep(0.35, 0.75, cloud));
        let base_l = luma(albedo);
        albedo = mix(albedo, mix(vec3f(base_l), albedo, 0.5) * 1.5 + vec3f(0.028, 0.03, 0.03), chalk * 0.72);
        albedo *= 0.84 + 0.3 * fbm(q.xy * 1.7 + q.zz * 1.3);
        let wash = smoothstep(0.5, 0.92, vnoise(vec2f((q.x + q.z * 0.7) * 26.0, q.y * 1.2 + cloud * 2.0))) * (1.0 - upf);
        albedo = mix(albedo, albedo * 0.78 + vec3f(0.05, 0.048, 0.042), wash * 0.3);
        rough = mix(rough, 0.62, saturate(chalk * 0.85 + wash * 0.3));
        s.clearcoat *= 1.0 - saturate(chalk * 0.8 + wash * 0.3);
        // branches drag along the flanks: bundles of long fine scratches, most only through the lacquer,
        // some down to the primer; and everywhere the faint swirl of years of wiping
        let along = vec2f(q.x * 2.2 + q.z * 1.5, (q.y + q.x * 0.06) * 210.0);
        let hairs = smoothstep(0.035, 0.0, abs(vnoise(along) - 0.5));
        let bundle = smoothstep(0.5, 0.78, fbm(vec2f(q.x * 1.3 + q.z, q.y * 5.0) + 23.0)) * smoothstep(0.2, 0.7, abs(n.z) + abs(n.x) * 0.5);
        let scr = hairs * bundle;
        let deep = scr * step(0.72, vnoise(along * vec2f(0.5, 0.11) + 9.0));
        albedo = mix(albedo, albedo * 1.2 + vec3f(0.05), scr * 0.55);
        albedo = mix(albedo, vec3f(0.3, 0.3, 0.29), deep * 0.8);
        rough = mix(rough, 0.6, scr * 0.8);
        s.clearcoat *= 1.0 - scr * 0.85;
        let swirl = vnoise(vec2f(length(q.xy - floor(q.xy * 0.7 + 0.5) / 0.7) * 300.0, q.z * 3.0));
        s.clearcoat *= 0.9 + 0.1 * swirl;
        // red oxide primer, the coat under the colour
        let primer_c = mix(vec3f(0.3, 0.125, 0.085), vec3f(0.27, 0.25, 0.23), 0.35 + 0.3 * fine);
        // ---- hands and boots. Round every door handle the colour is rubbed through to primer and then
        // to bright steel; the sills under the doors are kicked grey by boots climbing in
        var hd = 9.0;
        var kick = 0.0;
        if (vanf < 0.5) {
            hd = length(vec2f((q.x - 0.03) * 0.8, (q.y - 1.25) * 1.2));
            kick = (1.0 - smoothstep(0.62, 0.92, q.y)) * smoothstep(-0.3, -0.1, q.x) * (1.0 - smoothstep(1.0, 1.25, q.x));
        } else {
            hd = length(vec2f(min(min(abs(q.x - 0.95), abs(q.x - 0.02)), abs(q.x + 2.0)), (q.y - 0.66) * 1.25));
            kick = (1.0 - smoothstep(0.03, 0.2, q.y)) * smoothstep(0.0, 0.15, q.x) * (1.0 - smoothstep(1.75, 1.9, q.x)) * 0.8;
        }
        let flank = smoothstep(0.7, 0.95, abs(normalize(in.n).z));
        let hand = (1.0 - smoothstep(0.0, 0.26, hd + (blot - 0.5) * 0.3)) * flank;
        // (never a clean disc: the paint goes thin and matt first, and gives way in the grain of the wiping)
        let wipe = vnoise(vec2f(q.x * 9.0 + q.y * 4.0, (q.y - q.x * 0.4) * 90.0));
        let rubbed = max(hand * smoothstep(0.35, 0.75, wipe * 0.6 + fine * 0.5 + hand * 0.35), kick * flank * smoothstep(0.4, 0.72, fine * 0.6 + blot * 0.5));
        albedo = mix(albedo, albedo * 1.18 + vec3f(0.03), saturate(hand * 1.4) * 0.5);
        albedo = mix(albedo, primer_c, rubbed * 0.7);
        rough = mix(rough, 0.68, max(rubbed, hand * 0.7));
        s.clearcoat *= 1.0 - max(rubbed, saturate(hand * 1.3));
        // scuffs and knocks low down and on the corners: dull grey rubs
        let knock = smoothstep(0.66, 0.8, fbm(q.xy * 9.0 + q.zz * 7.0 + 41.0)) * (0.25 + 0.75 * low) * (0.4 + 0.6 * edge);
        albedo = mix(albedo, mix(albedo, vec3f(0.22, 0.22, 0.21), 0.6), knock * 0.7);
        rough = mix(rough, 0.7, knock * 0.7);
        s.clearcoat *= 1.0 - knock * 0.8;
        // ---- rust. It starts where water sits (sills, seams, the rolled edges) and eats outwards; round
        // every patch the paint has let go in rings: bare brown metal in the middle, a rim of primer where
        // the colour has flaked off but the undercoat holds, then a pale lip of lifted, milky paint
        // (water sits in the broad rolls of fenders and sills; a thin rail or a pillar sheds it)
        let roll = smoothstep(7.0, 12.0, curv) * (1.0 - smoothstep(22.0, 36.0, curv));
        let rf = blot * 0.75 + fine * 0.25 + low * mix(0.2, 0.15, vanf) + roll * mix(0.24, 0.09, vanf) - 0.07 * (1.0 - low) * (1.0 - roll);
        let rustm = smoothstep(0.765, 0.8, rf);
        let ring = smoothstep(0.715, 0.75, rf) * (1.0 - rustm);
        let lift = smoothstep(0.67, 0.71, rf) * (1.0 - smoothstep(0.715, 0.74, rf));
        let rtex = textureSampleLevel(tex_albedo, samp_repeat, q.xy * 0.9 + q.zz * 0.7, 20, 1.0).rgb;
        // (old rust is dark and scaly in the middle, powdery orange only at its growing edge)
        let core = smoothstep(0.8, 0.9, rf);
        let rust = mix(vec3f(0.2, 0.097, 0.045), vec3f(0.085, 0.047, 0.03), core * (0.5 + 0.5 * grain)) * (0.55 + 0.9 * saturate(luma(rtex) * 1.6)) * (0.75 + 0.5 * grain);
        // tears: under a rusting seam the rain carries brown down the paint
        let rf_up = fbm(vec2f(q.x, q.y + 0.09) * 5.0 + q.zz * 4.3 + vec2f(3.1, 7.7)) * 0.75 + fine * 0.1 + 0.075 + low * 0.2 + edge * 0.15;
        let rf_up2 = fbm(vec2f(q.x, q.y + 0.2) * 5.0 + q.zz * 4.3 + vec2f(3.1, 7.7)) * 0.75 + 0.14 + low * 0.2;
        let tearn = smoothstep(0.35, 0.75, vnoise(vec2f((q.x + q.z * 0.8) * 55.0, q.y * 2.0)));
        let tear = max(smoothstep(0.75, 0.82, rf_up), smoothstep(0.77, 0.84, rf_up2) * 0.6) * tearn * (1.0 - upf) * (1.0 - rustm);
        albedo = mix(albedo, albedo * vec3f(0.6, 0.4, 0.27) + vec3f(0.02, 0.008, 0.0), tear * 0.6);
        rough = mix(rough, 0.7, tear * 0.5);
        s.clearcoat *= 1.0 - tear * 0.6;
        // chips down to primer on the edges
        let chip = edge * smoothstep(0.62, 0.7, fine) * 0.7;
        albedo = mix(albedo, primer_c * 0.9, chip * (1.0 - rustm));
        albedo = mix(albedo, albedo * 1.3 + vec3f(0.05), lift * 0.7);
        albedo = mix(albedo, primer_c * (0.8 + 0.4 * grain), ring * 0.92);
        albedo = mix(albedo, rust, rustm);
        rough = mix(rough, 0.88, saturate(rustm + ring * 0.8 + chip * 0.5 + lift * 0.4));
        s.clearcoat *= 1.0 - saturate(rustm + ring + chip + lift * 0.7);
        if (rustm + ring > 0.01) {
            // the scale stands proud of the pit round it: a little relief so the light catches the rim
            let hgt = (rustm * (0.4 + 0.6 * grain) - ring * 0.5) * 0.0012;
            let sx = dpdx(in.wp);
            let sy = dpdy(in.wp);
            let r1 = cross(sy, n);
            let r2 = cross(n, sx);
            let det = dot(sx, r1);
            n = normalize(abs(det) * n - sign(det) * (dpdx(hgt) * r1 + dpdy(hgt) * r2));
            s.ao *= 1.0 - 0.25 * rustm * (1.0 - grain);
        }
    }

    // rain: surfaces open to the sky darken and shine; water beads on paint and metal
    let rainw = G.weather.y * mix(0.25, 1.0, s.sky_vis) * saturate(n.y * 0.7 + 0.75) * (1.0 - in.dry);
    if (rainw > 0.01 && model != M_FOLIAGE && model != M_GLASS && model != M_EMISSIVE) {
        let sealed = model == M_PAINT || model == M_METAL || model == M_LAMP_HEAD || model == M_LAMP_TAIL;
        if (!sealed) {
            albedo *= 1.0 - 0.28 * rainw;
        }
        rough = mix(rough, max(rough * 0.4, 0.06), rainw * 0.85);
        if (in.fade.w > 0.5 && vdist_m < 22.0) {
            // droplets: each cell of a fine grid may hold one bead that bulges the normal
            let q = in.lp * 62.0;
            let pq = vec2f(q.x + q.z * 0.7, q.y + q.z * 0.4);
            let cell = floor(pq);
            let h = hash22(cell);
            let d = fract(pq) - 0.5 - (h - 0.5) * 0.5;
            let rr = 0.12 + 0.2 * h.x;
            let inside = smoothstep(rr, rr * 0.55, length(d)) * step(0.45, h.y) * rainw;
            if (inside > 0.0) {
                let t1 = normalize(cross(n, vec3f(0.31, 0.87, 0.38)));
                let t2 = cross(n, t1);
                n = normalize(n + (t1 * d.x + t2 * d.y) * select(4.5, 0.9, model == M_METAL) * inside);
                rough = mix(rough, 0.04, inside * select(1.0, 0.0, model == M_METAL));
                s.clearcoat = max(s.clearcoat, inside);
            }
        }
    }

    // rain on the street: water stands in the hollows and the wheel paths, and the sky lies in it
    if (model == M_STREET && G.weather.y > 0.01) {
        let m = in.uv * 4.04;
        let low = smoothstep(0.5, 0.36, fbm(m * 0.21 + 9.0) - 0.1 * exp(-pow((abs(m.y) - 1.35) / 0.5, 2.0)));
        let film = low * smoothstep(0.15, 0.7, G.weather.y);
        albedo *= 1.0 - 0.4 * film;
        rough = mix(rough, 0.03, film);
        n = normalize(mix(n, normalize(in.n), film * 0.92));
    }

    // dirt / mud accumulation on the vehicle (tint.a carries the dirt level for non-wind meshes)
    // (only the truck and trailer carry a dirt level; for trees the same field is their wind phase)
    if (in.params.z == 0u && in.tint.a > 0.001 && in.fade.w > 0.5 && in.dry < 0.5) {
        let dirt = in.tint.a;
        let wetm = in.fade.z;
        let kind = in.fade.w;
        let np = in.lp * 4.0;
        let nz = fbm(np.xy + np.zz * 1.3) * 0.7 + vnoise(np.zy * 5.0 + np.xx * 3.0) * 0.3;
        let fine = vnoise(in.lp.xy * 37.0 + in.lp.zz * 29.0);
        var cake = 0.0;    // thick, lumpy mud
        var spat = 0.0;    // spatter and streaks thrown up by the wheels
        if (kind > 1.5) {
            // a wheel: the tread packs first, then the sidewalls, last the rim
            let r = length(in.lp.xy);
            let tread = smoothstep(0.5, 0.6, r);
            // mud packs into the grooves between the lugs first; the lug faces are wiped by the road
            let groove = tread * (1.0 - smoothstep(0.612, 0.634, r));
            // what the wheel flings at itself packs where it cannot be thrown off again: under the lip of
            // the rim, in the corner where the disc meets the hub, on the shoulder blocks. Never evenly:
            // it sits in arcs and clumps, and the proud faces (hub cover, nuts, lug faces) stay bare
            let clump = vnoise(in.lp.xy * 7.0 + in.lp.zz * 3.0) * 0.6 + vnoise(in.lp.xy * 19.0 + 5.0) * 0.4;
            let lip = smoothstep(0.19, 0.245, r) * (1.0 - smoothstep(0.264, 0.28, r));
            let nave = smoothstep(0.094, 0.104, r) * (1.0 - smoothstep(0.11, 0.165, r)) * (1.0 - smoothstep(0.125, 0.18, in.lp.z));
            let dish = (lip * 0.95 + nave * 0.8) * smoothstep(0.25, 0.6, clump) * step(0.0, in.lp.z);
            let shoulder = smoothstep(0.45, 0.53, r) * (1.0 - tread) * smoothstep(0.4, 0.7, clump);
            let amount = dirt * (0.3 + 0.5 * tread + 0.9 * groove + 0.75 * dish + 0.4 * shoulder);
            cake = smoothstep(0.45, 0.7, amount + (nz - 0.5) * 0.25);
            // spatter: fine dots everywhere, long drops flung outwards along the radius on the walls
            let ang = atan2(in.lp.y, in.lp.x);
            let flung = smoothstep(0.62, 0.8, vnoise(vec2f(ang * 38.0, r * 7.0 + in.lp.z * 3.0))) * (1.0 - tread) * smoothstep(0.27, 0.34, r);
            spat = smoothstep(0.66, 0.76, fine * 0.6 + vnoise(in.lp.xy * 71.0) * 0.4) * smoothstep(0.2, 0.5, amount);
            spat = max(spat, flung * smoothstep(0.3, 0.7, dirt) * 0.8);
        } else if (kind > 0.5) {
            // bodywork, in chassis coordinates: x forward, y up, z right; the hubs are at y = 0.
            // Mud is not a tide that rises evenly. A wheel packs it into its own arch and on whatever hangs
            // behind it; it throws the rest off along the tangent, up and back, as drops that land in streaks
            // pointing away from the wheel; what the road throws up cakes the sills and the belly. Higher
            // up there is only spatter, thinning out to nothing.
            let vanf = step(0.5, G.veh_wade.z);
            let car = step(1.5, G.veh_wade.z);
            let wr = mix(mix(0.64, 0.43, vanf), 0.3625, car);
            let wy = mix(0.0, -0.03, vanf) * (1.0 - car);
            var arch = 0.0;
            var fan = 0.0;
            var streak = 0.0;
            for (var a = 0; a < 3; a++) {
                let ax = mix(array<f32, 3>(2.30, -1.60, -2.95)[a], array<f32, 3>(1.15, -1.15, -1.15)[a] * mix(1.0, 1.262, car), vanf);
                let d = vec2f(in.lp.x - ax, in.lp.y - wy);
                let dist = length(d);
                arch = max(arch, 1.0 - smoothstep(wr + 0.06, wr + 0.36, dist));
                // (most of it leaves the tyre behind the wheel and above the hub)
                let back = smoothstep(0.45, -0.55, d.x / max(dist, 0.01));
                let reach = 1.0 - smoothstep(wr, wr + mix(1.15, 0.8, vanf), dist);
                let f = reach * reach * (0.3 + 0.7 * back);
                fan = max(fan, f);
                let ang = atan2(d.y, d.x);
                let ray = vnoise(vec2f(ang * 46.0 + f32(a) * 5.0, dist * 2.2 + in.lp.z * 0.7)) * 0.6 + vnoise(vec2f(ang * 17.0 + f32(a) * 3.0, dist * 0.9)) * 0.4;
                streak = max(streak, f * ray);
            }
            let side = smoothstep(0.45, 0.9, abs(in.lp.z));
            // height above the road, and the ragged line the road spray reaches to
            let hg = in.lp.y + wr;
            let rag = (nz - 0.5) * 0.5 + (fine - 0.5) * 0.12;
            let sill = 1.0 - smoothstep(mix(0.5, 0.3, vanf), mix(1.0, 0.62, vanf), hg + rag);
            let splash_top = 1.0 - smoothstep(mix(1.35, 0.85, vanf), mix(2.4, 1.55, vanf), hg + rag * 0.6);
            let facing_down = smoothstep(0.25, -0.5, n.y);
            let under = facing_down * (1.0 - smoothstep(mix(0.7, 0.35, vanf), mix(1.5, 0.8, vanf), hg));
            let rear = smoothstep(-3.3, -3.95, in.lp.x) * (1.0 - vanf) * (1.0 - smoothstep(1.0, 1.7, hg));
            // flat tops shed what lands on them unless it is thick
            let top = mix(1.0, 0.55, smoothstep(0.5, 0.9, n.y));
            let amount = dirt * (1.15 * arch * mix(0.55, 1.0, side) + 0.95 * sill * sill + 0.75 * under + 0.3 * rear) * top;
            cake = smoothstep(0.5, 0.74, amount + (nz - 0.5) * 0.2);
            // spatter: three sizes of drop, more of them the nearer the wheel that threw them
            let dens = saturate(dirt * (0.95 * fan * mix(0.35, 1.0, side) + 0.5 * sill + 0.3 * rear + 0.12) * splash_top * (1.0 - cake));
            let d1 = vnoise(in.lp.xy * 163.0 + in.lp.zz * 131.0);
            let d2 = vnoise(in.lp.xy * 61.0 + in.lp.zz * 47.0 + 9.0);
            let d3 = vnoise(in.lp.xy * 23.0 + in.lp.zz * 19.0 + 4.0);
            // (a clean truck has none at all: the thresholds only come within reach of the noise as it gets dirty)
            let dk = smoothstep(0.06, 0.9, dens);
            let t1 = mix(1.04, 0.62, dk);
            let t2 = mix(1.05, 0.68, dk);
            let t3 = mix(1.08, 0.76, dk);
            let drops = max(max(smoothstep(t1, t1 + 0.04, d1), smoothstep(t2, t2 + 0.03, d2)), smoothstep(t3, t3 + 0.02, d3));
            spat = max(drops, smoothstep(0.62 - dk * 0.2, 0.78 - dk * 0.2, streak + dk * 0.35) * smoothstep(0.15, 0.5, dk));
            spat = min(spat * 1.7, 1.0);
        } else {
            let hrel = in.wp.y - G.veh_pos.y;
            let low = 1.0 - smoothstep(-0.5, 1.5, hrel);
            let amount = dirt * (0.35 + 1.4 * low);
            cake = smoothstep(1.0 - amount, 1.0 - amount + 0.3, nz + low * 0.25);
        }
        // the mud itself is the photographed mud of the road, projected from three sides in the
        // part's own coordinates so that it stays put as the truck moves
        let nl = abs(normalize(cross(dpdx(in.lp), dpdy(in.lp))));
        let tw = nl * nl * nl / max(dot(nl * nl, nl), 1e-4);
        let ms = 2.3;
        let tx = textureSample(tex_albedo, samp_repeat, in.lp.zy * ms, 4);
        let ty = textureSample(tex_albedo, samp_repeat, in.lp.xz * ms, 4);
        let tz = textureSample(tex_albedo, samp_repeat, in.lp.xy * ms, 4);
        let mtex = tx * tw.x + ty * tw.y + tz * tw.z;
        // lumps decide where the edge of a patch runs, so it is ragged, never a smooth blob
        // ... with a thin smear of splashes round every thick patch
        let thin = smoothstep(0.08, 0.5, cake) * smoothstep(0.35, 0.7, fine * 0.6 + mtex.a * 0.5);
        cake = smoothstep(0.3, 0.75, cake + (mtex.a - 0.5) * 0.45 * smoothstep(0.0, 0.25, cake));
        // thick mud stays wet longest; wet mud is dark with a dull sheen, dried mud pale and dusty
        let wk = saturate(wetm * (0.6 + 0.8 * cake) + (fine - 0.5) * 0.3 * wetm);
        let dry = 1.0 - wk;
        // drying, the mud shrinks and breaks into plates the size of a coin. Every plate dries to its own
        // shade and curls at the rim; the thin ones let go and fall, and leave only a dusty ghost behind
        var crack = 0.0;
        var plate = 0.5;
        var gone = 0.0;
        if (cake > 0.03 && dry > 0.03 && vdist_m < 30.0) {
            var pc = in.lp.xy;
            if (tw.x > max(tw.y, tw.z)) { pc = in.lp.zy; } else if (tw.y > tw.z) { pc = in.lp.xz; }
            let gq = pc * 30.0 + (vec2f(vnoise(pc * 11.0), vnoise(pc * 11.0 + 17.0)) - 0.5) * 1.4;
            let ci = floor(gq);
            let cf = fract(gq);
            var f1 = 9.0;
            var f2 = 9.0;
            var id = vec2f(0.0);
            for (var j = -1; j <= 1; j++) {
                for (var i = -1; i <= 1; i++) {
                    let o = vec2f(f32(i), f32(j));
                    let dd = length(o + hash22(ci + o) - cf);
                    if (dd < f1) { f2 = f1; f1 = dd; id = ci + o; } else if (dd < f2) { f2 = dd; }
                }
            }
            let lod = 1.0 - smoothstep(12.0, 30.0, vdist_m);
            crack = (1.0 - smoothstep(0.025, 0.1, f2 - f1)) * dry * lod;
            plate = hash12(id + 3.3);
            gone = step(0.6 + 0.34 * cake, plate) * smoothstep(0.3, 0.8, dry) * lod;
        }
        let ghost = gone * cake;
        cake *= 1.0 - gone * 0.9;
        let m = max(max(cake, spat * 0.92), max(thin * 0.45, ghost * 0.3));
        let mgrey = vec3f(luma(mtex.rgb));
        let mud_wet = mix(mgrey, mtex.rgb, 0.85) * vec3f(0.92, 0.89, 0.86);
        let mud_dry = (mix(mgrey, mtex.rgb, 0.6) * 0.95 + vec3f(0.12, 0.1, 0.075)) * (0.82 + 0.36 * plate);
        var mud_col = mix(mud_dry, mud_wet, wk);
        mud_col *= 1.0 - 0.6 * crack * saturate(cake * 2.0);
        albedo = mix(albedo, mud_col, m * 0.97);
        rough = mix(rough, mix(0.96, 0.28, wk * wk), m);
        s.metal *= 1.0 - m;
        s.clearcoat *= 1.0 - m;
        emissive *= 1.0 - m * 0.7;
        if (m > 0.02) {
            // relief from the mud's own height, finer than any polygon; cracks are cut into it
            let hgt = (mtex.a * 0.012 - crack * 0.006) * max(cake, m * 0.3) + spat * 0.0015;
            let sx = dpdx(in.wp);
            let sy = dpdy(in.wp);
            let r1 = cross(sy, n);
            let r2 = cross(n, sx);
            let det = dot(sx, r1);
            let grad = sign(det) * (dpdx(hgt) * r1 + dpdy(hgt) * r2);
            n = normalize(abs(det) * n - grad);
            // crevices are darker, and a thick patch shades its own edge
            s.ao *= mix(1.0, 0.55 + 0.45 * mtex.a, m) * (1.0 - 0.4 * crack * cake);
        }
        // thin dust film everywhere
        let lowf = 1.0 - smoothstep(0.4, 1.9, in.lp.y);
        let film = saturate(dirt * 1.1) * (0.25 + 0.75 * select(0.6, lowf, kind > 0.5 && kind < 1.5)) * (0.7 + 0.3 * nz);
        // (rain and dew run it into streaks down the panels)
        let run = 0.7 + 0.6 * vnoise(vec2f((in.lp.x + in.lp.z) * 17.0, in.lp.y * 1.1));
        albedo = mix(albedo, vec3f(0.31, 0.27, 0.21), saturate(film * 0.55 * run) * (1.0 - m));
        rough = mix(rough, 0.8, film * 0.6 * (1.0 - m));
        s.clearcoat *= 1.0 - film * 0.85;
    }

    // wading: whatever went under water comes out dark and dripping, with a ragged tide mark
    if (in.params.z == 0u && in.fade.w > 0.5 && G.veh_wade.y > 0.01 && model != M_GLASS) {
        var wk = G.veh_wade.y;
        if (in.fade.w < 1.5) {
            let rag = (vnoise(in.lp.xz * 7.0 + in.lp.yy) - 0.5) * 0.07 + (vnoise(in.lp.xz * 31.0) - 0.5) * 0.025;
            // the mark creeps down as the panel drains
            let edge = G.veh_wade.x - (1.0 - wk) * 0.25 + rag;
            wk = smoothstep(0.0, 0.25, wk) * smoothstep(edge + 0.02, edge - 0.03, in.lp.y);
        } else {
            wk = smoothstep(0.0, 0.5, wk) * 0.9;
        }
        let sealed = model == M_PAINT || model == M_METAL;
        albedo *= 1.0 - select(0.3, 0.12, sealed) * wk;
        rough = mix(rough, select(0.14, 0.07, sealed), wk * 0.9);
    }

    s.albedo = albedo;
    s.n = n;
    s.rough = clamp(rough, 0.03, 1.0);
    lamp_self = step(0.5, in.fade.w);
    var col = shade(s, in.wp, in.pos.xy) + emissive;
    return vec4f(col, alpha);
}

@fragment
fn fs(in: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    if (fade_discard(in)) { discard; }
    if (in.params.y == M_STREET && street_gone(in)) { discard; }
    if (decal_gone(in)) { discard; }
    return shade_mesh(in, front, 1.0);
}

@fragment
fn fs_cutout(in: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    let a = faded_alpha(in);
    if (a < 0.08) { discard; }
    return shade_mesh(in, front, a);
}

// Transparent glass: reflection + tint + dirt, premultiplied alpha. color.a = crack amount.
@fragment
fn fs_glass(in: VOut, @builtin(front_facing) front: bool) -> @location(0) vec4f {
    var n = normalize(in.n);
    let to_cam = G.cam_pos.xyz - in.wp;
    let vdist = length(to_cam);
    let v = to_cam / vdist;
    if (dot(n, v) < 0.0) { n = -n; }
    let lens = in.uv.x > 50.0;
    if (lens) {
        // pressed ribs that spread the beam: they break up whatever the glass mirrors into fine bands
        let fph = (in.lp.z + in.lp.y * 0.3) * 170.0;
        let rib = sin(fph) * (1.0 - smoothstep(0.9, 2.4, fwidth(fph)));
        n = normalize(n + normalize(cross(n, vec3f(0.0, 1.0, 0.0)) + vec3f(1e-4)) * rib * 0.3);
    }
    let ndv = max(dot(n, v), 0.02);
    // (a pane with the dark of a cab or a room behind it mirrors far more than bare glass in a laboratory)
    let fres = 0.13 + 0.87 * pow(saturate(1.0 - ndv), 4.0);
    let aux = textureSampleLevel(aux_tex, samp_clamp, world_uv(in.wp.xz), 0.0);
    let r = reflect(-v, n);
    // panes mirror the real scene where the mirror pass traced it
    let mir = rt_mirror(in.pos.xy);
    var col = mix(env_color(r, 0.02) * mix(0.45, 1.0, aux.g), mir.rgb, mir.a) * fres;
    // sun glint
    let h = normalize(v + G.sun_dir.xyz);
    let sh = sun_shadow(in.wp, n, vdist);
    col += G.sun_color.rgb * sh * d_ggx(saturate(dot(n, h)), 0.02) * 0.012 * fres * 8.0;
    var a = 0.14 + fres * 0.85;
    // dust and mud film (dirt level in tint.a), heavier low down
    let dirt = in.tint.a;
    let np = in.lp * 5.0;
    let nz = fbm(np.xy + np.zz * 1.3);
    // (no scratches and a thinner film of dirt on the Mazda, a nearly new car)
    let wear = select(1.0, 0.0, G.veh_wade.z > 1.5 && in.fade.w > 0.5);
    let film = mix(0.4, 1.0, wear) * saturate(0.06 + dirt * (0.3 + 0.9 * smoothstep(1.0 - dirt, 1.1, nz + 0.25)));
    let amb = ambient_irradiance(n) * mix(0.5, 1.0, aux.g) + G.sun_color.rgb * sh * saturate(dot(n, G.sun_dir.xyz)) * 0.3;
    col += vec3f(0.22, 0.17, 0.11) * amb * film;
    a += film * 0.8;
    // years of grit: hairline scratches that catch the light, a haze where the wiper or a rag has rubbed
    let sq = in.lp * 1.0;
    let hair = smoothstep(0.03, 0.0, abs(vnoise(vec2f(sq.z * 6.0 + sq.x * 4.0, (sq.y + sq.z * 0.4 + sq.x * 0.3) * 260.0)) - 0.5)) * smoothstep(0.45, 0.75, fbm(sq.zy * 3.0 + sq.xx * 2.0));
    col += amb * vec3f(0.5, 0.52, 0.52) * hair * wear * 0.35;
    a += hair * wear * 0.25;
    if (lens) {
        let tintc = in.color.rgb;
        if (min(tintc.r, min(tintc.g, tintc.b)) < 0.9) {
            // dyed glass: it has a colour of its own, and the red ones glow with the lamp behind them
            let red = step(tintc.g, 0.2);
            let lit = red * (0.01 + G.misc.y * 1.6 + G.veh_pos.w * 0.03);
            col += tintc * (amb * 0.22 + vec3f(lit));
            a = max(a, 0.62);
        } else {
            // clear glass gone a little cloudy, with sand pits
            let pit = smoothstep(0.8, 0.92, vnoise(in.lp.zy * 420.0 + in.lp.xx * 300.0));
            col += amb * vec3f(0.3) * (0.05 + pit * wear * 0.5);
            a += 0.05 + pit * wear * 0.35;
        }
    }
    // cracks
    let crack = 1.0 - in.color.a;
    if (crack > 0.01) {
        let c1 = abs(vnoise(in.lp.zy * 23.0 + in.lp.xx * 17.0) - 0.5);
        let c2 = abs(vnoise(in.lp.yz * 61.0 + in.lp.xx * 43.0 + 7.0) - 0.5);
        let lines = smoothstep(0.035 * crack, 0.0, c1) + smoothstep(0.02 * crack, 0.0, c2) * 0.6;
        let k = saturate(lines) * saturate(crack * 2.0);
        col += amb * vec3f(0.75, 0.8, 0.8) * k * 0.6;
        a += k * 0.7;
    }
    return vec4f(col, saturate(a));
}

// The mirror pass (half resolution, its own buffer): one ray for every pixel of glass ...
@fragment
fn fs_glass_mirror(in: VOut) -> @location(0) vec4f {
    var n = normalize(in.n);
    let to_cam = G.cam_pos.xyz - in.wp;
    let v = normalize(to_cam);
    if (dot(n, v) < 0.0) { n = -n; }
    let scene_z = textureSampleLevel(lind_tex, samp_clamp, in.pos.xy * 2.0 * G.screen.zw, 0.0).r;
    if (dot(-to_cam, G.cam_fwd.xyz) > scene_z + 0.25 || !RT_RAYS) { discard; }
    let r = reflect(-v, n);
    let rr = rt_radiance(in.wp + n * 0.04, r, 160.0, env_color(r, 0.02), false);
    return vec4f(rr.rgb, 1.0);
}

// ... and of polished metal (the truck's mirrors); every other pixel of the model is dropped at once.
@fragment
fn fs_metal_mirror(in: VOut) -> @location(0) vec4f {
    if (in.params.y != M_METAL || in.params.w == 0u || in.params.w > 26u || !RT_RAYS) { discard; }
    var n = normalize(in.n);
    let to_cam = G.cam_pos.xyz - in.wp;
    let v = normalize(to_cam);
    if (dot(n, v) < 0.0) { n = -n; }
    let scene_z = textureSampleLevel(lind_tex, samp_clamp, in.pos.xy * 2.0 * G.screen.zw, 0.0).r;
    if (dot(-to_cam, G.cam_fwd.xyz) > scene_z + 0.12) { discard; }
    let r = reflect(-v, n);
    let rr = rt_radiance(in.wp + n * 0.04, r, 160.0, env_color(r, 0.02), false);
    return vec4f(rr.rgb, 1.0);
}

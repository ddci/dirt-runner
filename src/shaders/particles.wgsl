// Billboard particles (mud chunks, spray, dust, smoke). Group 2: t0 = scene colour, t1 = linear depth.
@group(2) @binding(0) var t0: texture_2d<f32>;
@group(2) @binding(1) var t1: texture_2d<f32>;

struct VOut {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
    @location(2) params: vec4f,
    @location(3) z: f32,
    @location(4) sun: vec3f,   // direct sun light on the particle colour
    @location(5) lbb: vec3f,   // sun direction in billboard space (right, up, towards camera)
    @location(6) glint: vec3f, // the sun as a wet skin mirrors it: uncoloured
    @location(7) skyl: vec3f,  // and the sky
};

@vertex
fn vs(@builtin(vertex_index) vi: u32, @location(0) pos_size: vec4f, @location(1) vel_stretch: vec4f, @location(2) color: vec4f, @location(3) params: vec4f) -> VOut {
    var corners = array<vec2f, 6>(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0));
    let c = corners[vi];
    let wp = pos_size.xyz;
    let size = pos_size.w;
    let to_cam = normalize(G.cam_pos.xyz - wp);
    var up = vec3f(0.0, 1.0, 0.0);
    var len = size;
    let sp = length(vel_stretch.xyz);
    if (vel_stretch.w > 0.0 && sp > 0.5) {
        up = vel_stretch.xyz / sp;
        len = size + sp * vel_stretch.w;
    }
    var right = cross(up, to_cam);
    if (dot(right, right) < 1e-4) { right = vec3f(1.0, 0.0, 0.0); }
    right = normalize(right);
    if (vel_stretch.w <= 0.0) {
        up = cross(to_cam, right);
        // rotate soft puffs a little so they don't look stamped
        let a = params.z * 6.283;
        let r2 = right * cos(a) + up * sin(a);
        up = up * cos(a) - right * sin(a);
        right = r2;
    }
    let p = wp + right * c.x * size + up * c.y * len;
    var o: VOut;
    o.pos = G.view_proj * vec4f(p, 1.0);
    o.uv = c;
    let dist = distance(G.cam_pos.xyz, wp);
    let sh = sun_shadow_fast(wp, dist);
    let aux = textureSampleLevel(aux_tex, samp_clamp, world_uv(wp.xz), 0.0);
    let light = G.sun_color.rgb * sh * 0.22 + ambient_irradiance(vec3f(0.0, 1.0, 0.0)) * mix(0.35, 1.0, aux.g) * 0.75;
    // headlights catch spray and dust at night
    var hl = vec3f(0.0);
    for (var i = 0; i < 2; i++) {
        let d = wp - G.lamp_pos[i].xyz;
        let dd = dot(d, d);
        let cone = dot(normalize(d), G.lamp_dir[i].xyz);
        hl += vec3f(1.0, 0.86, 0.62) * G.lamp_pos[i].w * smoothstep(G.lamp_dir[i].w, 0.97, cone) / (1.0 + dd * 0.06) * 0.25;
    }
    let amb = ambient_irradiance(vec3f(0.0, 1.0, 0.0)) * mix(0.35, 1.0, aux.g) * 0.75;
    let sun = G.sun_color.rgb * sh * 0.22;
    if (params.w > 0.5) {
        // lumps of mud are shaded as little solids in the fragment stage
        o.color = vec4f(color.rgb * (amb * params.y + hl), color.a);
        o.sun = color.rgb * sun * params.y;
    } else {
        o.color = vec4f(color.rgb * (light * params.y + hl), color.a);
        o.sun = vec3f(0.0);
    }
    o.glint = G.sun_color.rgb * sh + hl * 6.0;
    o.skyl = amb;
    let l = G.sun_dir.xyz;
    o.lbb = vec3f(dot(l, right), dot(l, normalize(up)), dot(l, to_cam));
    o.params = params;
    o.z = dot(p - G.cam_pos.xyz, G.cam_fwd.xyz);
    return o;
}

@fragment
fn fs(in: VOut) -> @location(0) vec4f {
    var r = length(in.uv);
    let soft = in.params.x;
    if (in.params.w > 2.5) {
        // a sheet of mud torn off the tread: holes open in it as it flies until only strings and drops are left
        let t = in.params.x;
        let sd = in.params.z * 57.0;
        let q = vec2f(in.uv.x * 1.5, in.uv.y * 2.6);
        let n0 = vnoise(q * 1.25 + sd) * 0.62 + vnoise(q * 3.4 - sd) * 0.38;
        let body = (1.0 - in.uv.x * in.uv.x) * (1.0 - in.uv.y * in.uv.y * in.uv.y * in.uv.y);
        let m = n0 * (0.42 + 0.58 * body);
        let th = mix(0.4, 0.62, t);
        if (m < th) { discard; }
        let e = 0.07;
        let gx = vnoise((q + vec2f(e, 0.0)) * 1.25 + sd) - vnoise((q - vec2f(e, 0.0)) * 1.25 + sd);
        let gy = vnoise((q + vec2f(0.0, e)) * 1.25 + sd) - vnoise((q - vec2f(0.0, e)) * 1.25 + sd);
        // thin at the torn edges, fat in the middle
        let thick = saturate((m - th) * 9.0);
        let fine = vnoise(q * 7.0 + sd * 1.3);
        let nb = normalize(vec3f(-gx * 6.0 + (fine - 0.5) * 0.5, -gy * 6.0, 0.22 + thick));
        let ndl = max(dot(nb, in.lbb), 0.0);
        let wet = saturate((in.params.w - 3.0) / 0.9);
        let hv = normalize(in.lbb + vec3f(0.0, 0.0, 1.0));
        let spec = pow(max(dot(nb, hv), 0.0), 60.0) * wet;
        // slop is darkest where it is thick; its wet skin throws back a little of the sky at a glancing angle
        let sky = 0.45 + 0.55 * saturate(nb.y * 0.5 + 0.5);
        let body_c = in.color.rgb * sky * (0.95 - 0.45 * thick) * (0.8 + 0.4 * fine);
        let sheen = in.color.rgb * 3.5 * wet * pow(1.0 - saturate(nb.z), 3.0);
        let c = body_c + sheen + in.sun * ndl * 1.5 + in.glint * spec * 0.4;
        let a = in.color.a * smoothstep(0.0, 0.2, thick) * (0.62 + 0.38 * thick);
        return vec4f(c * a, a);
    }
    if (r > 1.0) { discard; }
    if (in.params.w > 1.05) {
        // a drop of mud in flight: drawn out along its path, fat at the head and trailing to a point,
        // dark, with the sun and the sky sliding along its wet skin
        let yy = in.uv.y;
        let sd = in.params.z * 61.0;
        let wob = 1.0 + 0.16 * sin(yy * 5.0 + sd) * (1.0 - yy * yy);
        let wdt = sqrt(max(1.0 - yy * yy, 0.0)) * mix(0.32, 1.0, smoothstep(-1.0, 0.45, yy)) * wob;
        let rx = in.uv.x / max(wdt, 1e-3);
        if (abs(rx) > 1.0) { discard; }
        let nb = normalize(vec3f(rx, yy * 0.45, sqrt(max(1.0 - rx * rx, 0.0)) + 0.12));
        let ndl = max(dot(nb, in.lbb), 0.0);
        let wet = saturate((in.params.w - 1.1) / 0.9);
        let hv = normalize(in.lbb + vec3f(0.0, 0.0, 1.0));
        let spec = pow(max(dot(nb, hv), 0.0), 70.0) * (0.25 + 0.75 * wet);
        // (a second, softer glint: the bright sky overhead on the upper flank of the drop)
        let skyn = normalize(vec3f(in.lbb.x * 0.3, 0.8, 0.6));
        let sheen = pow(max(dot(nb, skyn), 0.0), 9.0) * (0.2 + 0.8 * wet);
        let c = in.color.rgb * (0.5 + 0.4 * nb.y) + in.sun * ndl * 1.3 + in.glint * spec * 0.55 + in.skyl * sheen * 0.28;
        let a = in.color.a * smoothstep(1.0, 0.7, abs(rx));
        return vec4f(c * a, a);
    }
    if (in.params.w > 0.5) {
        // a drop of mud: slightly ragged, rounded body, a wet glint
        let ang = atan2(in.uv.y, in.uv.x);
        let sd = in.params.z * 61.0;
        let edge = 0.8 + 0.12 * sin(ang * 2.0 + sd) + 0.08 * sin(ang * 3.0 + sd * 1.7);
        r = r / edge;
        if (r > 1.0) { discard; }
        let nb = normalize(vec3f(in.uv / edge, sqrt(max(1.0 - r * r, 0.0)) + 0.15));
        let ndl = max(dot(nb, in.lbb), 0.0);
        let wet = saturate(in.params.w - 1.0);
        let hv = normalize(in.lbb + vec3f(0.0, 0.0, 1.0));
        let spec = pow(max(dot(nb, hv), 0.0), 50.0) * wet;
        let sky = 0.65 + 0.35 * nb.y;
        let c = in.color.rgb * sky + in.sun * (ndl * 1.4 + spec * 3.0);
        let a = in.color.a * smoothstep(1.0, 0.8, r);
        return vec4f(c * a, a);
    }
    var a = mix(smoothstep(1.0, 0.72, r), exp(-r * r * 3.2) * (1.0 - r * r), soft);
    if (soft > 0.5) {
        let n = vnoise(in.uv * 2.6 + in.params.z * 37.0) * 0.6 + 0.55;
        a *= n;
        let sz = textureLoad(t1, vec2i(in.pos.xy), 0).r;
        a *= saturate((sz - in.z) / 0.5);
    }
    a *= in.color.a;
    let shade = mix(1.0 - 0.45 * r * r, 1.0, soft);
    return vec4f(in.color.rgb * shade * a, a);
}

// ---------------------------------------------------------------------------------------------------------
// Lamps as points of glare. Drawn after the fog, so a lamp half a kilometre off still shows as a spark.
struct GOut {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec3f,
    @location(2) shape: vec2f,   // x = how far the sprite was blown up to stay visible, y = streak strength
};

@vertex
fn vs_glow(@builtin(vertex_index) vi: u32, @location(0) pos_size: vec4f, @location(1) vel_stretch: vec4f, @location(2) color: vec4f, @location(3) params: vec4f) -> GOut {
    var corners = array<vec2f, 6>(vec2f(-1.0, -1.0), vec2f(1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, -1.0), vec2f(1.0, 1.0), vec2f(-1.0, 1.0));
    let c = corners[vi];
    var o: GOut;
    o.uv = c;
    o.color = vec3f(0.0);
    o.shape = vec2f(1.0, 0.0);
    o.pos = vec4f(2.0, 2.0, 2.0, 1.0);
    let wp = pos_size.xyz;
    let d = wp - G.cam_pos.xyz;
    let z = dot(d, G.cam_fwd.xyz);
    if (z < 0.6) { return o; }
    let dist = length(d);
    let clip = G.view_proj * vec4f(wp, 1.0);
    let ndc = clip.xy / clip.w;
    // is the lamp itself in view? five looks at the depth round its centre, so it fades behind an edge
    let dim = vec2f(textureDimensions(t1));
    let px = (ndc * vec2f(0.5, -0.5) + 0.5) * dim;
    var offs = array<vec2f, 5>(vec2f(0.0, 0.0), vec2f(1.6, 0.6), vec2f(-1.6, -0.6), vec2f(0.6, -1.6), vec2f(-0.6, 1.6));
    var vis = 0.0;
    for (var i = 0; i < 5; i++) {
        let q = px + offs[i];
        if (q.x >= 0.0 && q.y >= 0.0 && q.x < dim.x && q.y < dim.y) {
            let sz = textureLoad(t1, vec2i(q), 0).r;
            vis += step(z - max(0.45, z * 0.004), sz);
        }
    }
    vis *= 0.2;
    if (vis <= 0.0) { return o; }
    // never smaller than a few pixels: a far lamp is a spark, not nothing
    let px_world = dist * 2.0 / (G.view_proj[1][1] * G.screen.y);
    let r_true = pos_size.w;
    let r = max(r_true, px_world * 3.2);
    let blow = r_true / r;
    let right = normalize(cross(vec3f(0.0, 1.0, 0.0), d));
    let up = normalize(cross(d, right));
    let p = wp + (right * c.x + up * c.y) * r;
    o.pos = G.view_proj * vec4f(p, 1.0);
    // haze eats distant light, but far less than it eats a lit wall
    let haze = exp(-dist * G.fog_color.a * 0.55);
    o.color = color.rgb * vis * haze * mix(pow(blow, 0.7), 1.0, 0.18);
    o.shape = vec2f(blow, params.x);
    return o;
}

@fragment
fn fs_glow(in: GOut) -> @location(0) vec4f {
    let r = length(in.uv);
    if (r > 1.0) { discard; }
    // near: a soft ball of glare round the bulb. far (blown up): a tight spark.
    let tight = mix(26.0, 7.0, saturate(in.shape.x * 1.5));
    let core = exp(-r * r * tight);
    let halo = pow(1.0 - r, 3.0) * 0.16 * saturate(in.shape.x * 2.0);
    let streak = (exp(-abs(in.uv.y) * 26.0) * exp(-abs(in.uv.x) * 2.2) + exp(-abs(in.uv.x) * 26.0) * exp(-abs(in.uv.y) * 3.5) * 0.6) * 0.22 * (1.0 - r);
    let k = core + halo + streak;
    return vec4f(in.color * k, 0.0);
}

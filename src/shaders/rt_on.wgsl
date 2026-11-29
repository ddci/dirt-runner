// ---------------------------------------------------------------------------
// Hardware ray tracing (bind group 1, bindings 5..9). Only compiled in when the GPU and the driver
// offer ray queries; otherwise rt_off.wgsl supplies inert stand-ins with the same names.
// ---------------------------------------------------------------------------
@group(1) @binding(5) var rt_tlas: acceleration_structure;
// per instance kind: x = first triangle record, y = first uv record, z = 0 opaque mesh / 1 cut-out foliage / 2 terrain
@group(1) @binding(6) var<storage, read> rt_models: array<vec4u>;
// per triangle: colour (5:6:5, square-root encoded) and octahedral object-space normal (8:8)
@group(1) @binding(7) var<storage, read> rt_tris: array<u32>;
// per cut-out triangle, two entries: (uv0, uv1), (uv2, texture layer, -)
@group(1) @binding(8) var<storage, read> rt_uvs: array<vec4f>;
const RT_RAYS: bool = true;

fn rt_terrain_normal(xz: vec2f) -> vec3f {
    let e = 0.6;
    let hx = base_height(xz + vec2f(e, 0.0)) - base_height(xz - vec2f(e, 0.0));
    let hz = base_height(xz + vec2f(0.0, e)) - base_height(xz - vec2f(0.0, e));
    return normalize(vec3f(-hx, 2.0 * e, -hz));
}

fn rt_cut_uv(m: vec4u, prim: u32, bary: vec2f) -> vec3f {
    let i = (m.y + prim) * 2u;
    let a = rt_uvs[i];
    let b = rt_uvs[i + 1u];
    let uv = a.xy * (1.0 - bary.x - bary.y) + a.zw * bary.x + b.xy * bary.y;
    return vec3f(uv, b.z);
}

// Does a candidate hit on non-opaque geometry count?
fn rt_accept(c: RayIntersection, o: vec3f, d: vec3f) -> bool {
    // the only non-opaque geometry is foliage: the leaf texture decides
    let m = rt_models[c.instance_custom_data];
    let u = rt_cut_uv(m, c.primitive_index, c.barycentrics);
    return textureSampleLevel(tex_albedo, samp_repeat, u.xy, i32(u.z), 1.5).a > 0.42;
}

// 1 if nothing lies between `o` and `o + d * tmax`. `mask`: 1 = solid things only, 3 = foliage as well
// (every leaf card the ray crosses is then tested against its texture, which is what makes it costly).
fn rt_visible(o: vec3f, d: vec3f, tmax: f32, mask: u32) -> f32 {
    var rq: ray_query;
    rayQueryInitialize(&rq, rt_tlas, RayDesc(RAY_FLAG_TERMINATE_ON_FIRST_HIT, mask, 0.002, tmax, o, d));
    while (rayQueryProceed(&rq)) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if (rt_accept(c, o, d)) {
            rayQueryConfirmIntersection(&rq);
        }
    }
    let h = rayQueryGetCommittedIntersection(&rq);
    if (h.kind != RAY_QUERY_INTERSECTION_NONE) {
        return 0.0;
    }
    return 1.0;
}

fn rt_oct_decode(e: vec2f) -> vec3f {
    var n = vec3f(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
    let t = max(-n.z, 0.0);
    n.x += select(t, -t, n.x >= 0.0);
    n.y += select(t, -t, n.y >= 0.0);
    return normalize(n);
}

// What the coarse ground looks like from afar: its splat weights times the mean colour of each layer.
fn rt_terrain_albedo(xz: vec2f) -> vec3f {
    let uvw = world_uv(xz);
    let sp = textureSampleLevel(splat_tex, samp_clamp, uvw, 0.0);
    let aux = textureSampleLevel(aux_tex, samp_clamp, uvw, 0.0);
    let wg = max(1.0 - sp.r - sp.g - sp.b - sp.a, 0.0);
    let uv = xz / 2.7;
    var c = textureSampleLevel(tex_albedo, samp_repeat, uv, 1, 7.0).rgb * wg;
    c += textureSampleLevel(tex_albedo, samp_repeat, uv, 3, 7.0).rgb * sp.r;
    c += textureSampleLevel(tex_albedo, samp_repeat, uv, 4, 7.0).rgb * sp.g;
    c += textureSampleLevel(tex_albedo, samp_repeat, uv, 5, 7.0).rgb * sp.b;
    c += textureSampleLevel(tex_albedo, samp_repeat, uv, 2, 7.0).rgb * sp.a;
    return c * (1.0 - 0.4 * saturate(aux.r + G.weather.y * 0.8));
}

// Radiance arriving at `o` from direction `d`: the nearest surface, lit by the sun (through the shadow
// cascades) and by the sky. rgb = radiance, a = hit distance, or -1 with `miss` when the ray escapes.
// `exact` tests every leaf card against its texture (mirror images need the leaf shapes). Without it a
// card counts as a solid sheet that lets half the light through: far cheaper, and for diffuse bounce light,
// which averages over a hemisphere anyway, indistinguishable.
fn rt_radiance(o: vec3f, d: vec3f, tmax: f32, miss: vec3f, exact: bool) -> vec4f {
    var rq: ray_query;
    if (exact) {
        rayQueryInitialize(&rq, rt_tlas, RayDesc(RAY_FLAG_NONE, 0xFFu, 0.002, tmax, o, d));
    } else {
        rayQueryInitialize(&rq, rt_tlas, RayDesc(RAY_FLAG_FORCE_OPAQUE, 0xFFu, 0.002, tmax, o, d));
    }
    while (rayQueryProceed(&rq)) {
        let c = rayQueryGetCandidateIntersection(&rq);
        if (rt_accept(c, o, d)) {
            rayQueryConfirmIntersection(&rq);
        }
    }
    let h = rayQueryGetCommittedIntersection(&rq);
    if (h.kind == RAY_QUERY_INTERSECTION_NONE) {
        return vec4f(miss, -1.0);
    }
    let p = o + d * h.t;
    let m = rt_models[h.instance_custom_data];
    var alb: vec3f;
    var n: vec3f;
    var thin = 0.0;
    if (m.z == 2u) {
        n = rt_terrain_normal(p.xz);
        alb = rt_terrain_albedo(p.xz);
    } else {
        let a = rt_tris[m.x + h.primitive_index];
        let c = vec3f(f32(a & 31u) / 31.0, f32((a >> 5u) & 63u) / 63.0, f32((a >> 11u) & 31u) / 31.0);
        alb = c * c;
        let e = vec2f(f32((a >> 16u) & 255u), f32((a >> 24u) & 255u)) / 127.5 - 1.0;
        n = normalize((h.object_to_world * vec4f(rt_oct_decode(e), 0.0)).xyz);
        if (m.z == 1u) {
            let u = rt_cut_uv(m, h.primitive_index, h.barycentrics);
            alb *= textureSampleLevel(tex_albedo, samp_repeat, u.xy, i32(u.z), 4.0).rgb;
            thin = 1.0;
        }
        if (dot(n, d) > 0.0) { n = -n; }
    }
    let sun = G.sun_dir.xyz;
    // leaves scatter light whichever side it comes from
    let ndl = mix(saturate(dot(n, sun)), 0.45, thin * 0.7);
    var direct = vec3f(0.0);
    if (ndl > 0.0 && sun.y > 0.0) {
        let sh = sun_shadow_fast(p + n * 0.06, distance(p, G.cam_pos.xyz));
        direct = G.sun_color.rgb * (ndl * sh / PI);
    }
    // the sky reaches the hit point as far as the canopy above it allows
    let vis = textureSampleLevel(aux_tex, samp_clamp, world_uv(p.xz), 0.0).g;
    let amb = ambient_irradiance(n) * mix(0.3, 1.0, vis) * mix(1.0, 0.6, thin);
    var rad = alb * (direct + amb);
    if (thin > 0.5 && !exact) {
        // the sheet stands for a card that is half holes: half of what lies behind shows through
        rad = mix(rad, miss * mix(0.45, 1.0, vis), 0.5);
    }
    return vec4f(rad, h.t);
}


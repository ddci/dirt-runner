// Shared by every lit shader when ray tracing is available: the result of the traced screen pass.
// rgb = indirect diffuse light, a = sun visibility; and the view depth each of its pixels was traced at.
@group(1) @binding(9) var rt_gi_tex: texture_2d<f32>;
@group(1) @binding(10) var rt_gid_tex: texture_2d<f32>;
// what the mirror rays found this frame, for the pixels that show water, glass or polished metal
@group(1) @binding(11) var rt_mirror_tex: texture_2d<f32>;

// rgb = what a mirror at this pixel reflects, a = 1 where a ray was traced for it
fn rt_mirror(frag_xy: vec2f) -> vec4f {
    if (G.debug.z > 0.5) { return vec4f(0.0); }
    return textureSampleLevel(rt_mirror_tex, samp_clamp, frag_xy * G.screen.zw, 0.0);
}

const RT_ON: bool = true;

// The traced result for this fragment. The buffers may be smaller than the screen, and along silhouettes a
// fragment may belong to a different surface than its neighbours: blend the four nearest traced pixels by
// how well their depth matches this fragment's.
fn rt_fetch(frag_xy: vec2f, vz: f32) -> vec4f {
    let dims = vec2i(textureDimensions(rt_gi_tex));
    let cell = max(G.rt.z, 1.0);
    let c = frag_xy / cell - 0.5;
    let b = vec2i(floor(c));
    let f = c - floor(c);
    var sum = vec4f(0.0);
    var wsum = 0.0;
    var near = vec4f(0.0);
    var nd = 1e9;
    for (var i = 0; i < 4; i++) {
        let o = vec2i(i & 1, i >> 1);
        let q = clamp(b + o, vec2i(0), dims - 1);
        let v = textureLoad(rt_gi_tex, q, 0);
        let dz = abs(textureLoad(rt_gid_tex, q, 0).r - vz);
        let wb = mix(1.0 - f.x, f.x, f32(o.x)) * mix(1.0 - f.y, f.y, f32(o.y));
        let w = (wb + 0.02) * saturate(1.0 - dz / (0.03 + 0.03 * vz));
        sum += v * w;
        wsum += w;
        if (dz < nd) {
            nd = dz;
            near = v;
        }
    }
    if (wsum < 1e-3) {
        return near;
    }
    return sum / wsum;
}

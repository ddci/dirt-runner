// 2D overlay: solid shapes and SDF text.
@group(0) @binding(0) var atlas: texture_2d<f32>;
@group(0) @binding(1) var samp: sampler;

struct VOut {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
    @location(1) color: vec4f,
};

@vertex
fn vs(@location(0) pos: vec2f, @location(1) uv: vec2f, @location(2) color: vec4f) -> VOut {
    var o: VOut;
    o.pos = vec4f(pos, 0.0, 1.0);
    o.uv = uv;
    o.color = color;
    return o;
}

@fragment
fn fs(in: VOut) -> @location(0) vec4f {
    var a = in.color.a;
    if (in.uv.x >= 0.0) {
        let d = textureSampleLevel(atlas, samp, in.uv, 0.0).r;
        let w = max(fwidth(d) * 0.75, 0.01);
        a *= smoothstep(0.5 - w, 0.5 + w, d);
    }
    // colours are authored in sRGB and the target is non-sRGB: pass through
    return vec4f(in.color.rgb, a);
}

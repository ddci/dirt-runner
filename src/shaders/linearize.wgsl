// Converts the multisampled reverse-Z depth buffer into linear view depth (metres).
@group(2) @binding(0) var depth_ms: texture_depth_multisampled_2d;

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4f {
    let p = vec2f(f32((vi << 1u) & 2u), f32(vi & 2u));
    return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    let d = textureLoad(depth_ms, vec2i(pos.xy), 0);
    let z = G.cam_fwd.w / max(d, 1e-7);
    return vec4f(min(z, 100000.0), 0.0, 0.0, 1.0);
}

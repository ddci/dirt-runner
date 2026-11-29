// Stand-ins used when hardware ray tracing is not available: same names as rt_on.wgsl, no effect.
const RT_ON: bool = false;
const RT_RAYS: bool = false;

fn rt_visible(o: vec3f, d: vec3f, tmax: f32, mask: u32) -> f32 {
    return 1.0;
}
fn rt_radiance(o: vec3f, d: vec3f, tmax: f32, miss: vec3f, exact: bool) -> vec4f {
    return vec4f(miss, -1.0);
}
fn rt_fetch(frag_xy: vec2f, vz: f32) -> vec4f {
    return vec4f(0.0, 0.0, 0.0, -1.0);
}
fn rt_mirror(frag_xy: vec2f) -> vec4f {
    return vec4f(0.0);
}

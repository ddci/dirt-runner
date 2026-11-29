// For shaders that read the traced screen pass but cast no rays of their own.
const RT_RAYS: bool = false;

fn rt_visible(o: vec3f, d: vec3f, tmax: f32, mask: u32) -> f32 {
    return 1.0;
}
fn rt_radiance(o: vec3f, d: vec3f, tmax: f32, miss: vec3f, exact: bool) -> vec4f {
    return vec4f(miss, -1.0);
}

// Sky dome drawn as a fullscreen triangle at the far plane.
struct VOut {
    @builtin(position) pos: vec4f,
    @location(0) ndc: vec2f,
};

@vertex
fn vs(@builtin(vertex_index) vi: u32) -> VOut {
    var o: VOut;
    let p = vec2f(f32((vi << 1u) & 2u), f32(vi & 2u)) * 2.0 - 1.0;
    o.pos = vec4f(p, 0.0, 1.0);
    o.ndc = p;
    return o;
}

// Fair-weather cumulus: billows folded into one another by a slow warp, ragged at the edges.
fn cloud_density(uv: vec2f) -> f32 {
    let t = G.cam_pos.w * 0.004;
    let warp = vec2f(fbm(uv * 0.55 + vec2f(t, 3.1)), fbm(uv * 0.55 + vec2f(7.3, -t))) - 0.5;
    let q = uv + warp * 1.3;
    let n = fbm(q * 0.8 + vec2f(t, t * 0.4)) * 0.58 + fbm(q * 2.6 - vec2f(t * 1.7, 0.0)) * 0.28 + fbm(q * 7.5 + vec2f(0.0, t * 2.5)) * 0.14;
    let cov = mix(0.62, 0.36, G.quality.w);
    return smoothstep(cov, cov + 0.24, n);
}

// High, thin ice cloud: long combed streaks far above the cumulus.
fn cirrus_density(uv: vec2f) -> f32 {
    let t = G.cam_pos.w * 0.0015;
    let w = fbm(uv * 0.25 + vec2f(11.0, t)) - 0.5;
    let s = vec2f(uv.x * 0.22 + uv.y * 0.11, uv.y * 1.9 - uv.x * 0.6) + w * 1.4;
    let n = fbm(s + vec2f(t * 2.0, 0.0)) * 0.7 + fbm(s * 3.1) * 0.3;
    return smoothstep(0.5, 0.82, n) * smoothstep(0.35, 0.6, fbm(uv * 0.12 + 40.0));
}

@fragment
fn fs(in: VOut) -> @location(0) vec4f {
    let wp4 = G.inv_view_proj * vec4f(in.ndc, 1.0, 1.0);
    let dir = normalize(wp4.xyz / wp4.w - G.cam_pos.xyz);
    var col = sky_color(dir);
    let sun = G.sun_dir.xyz;
    let cs = dot(dir, sun);
    // sun disc + tight corona
    let disc = smoothstep(0.99975, 0.99992, cs);
    col += G.sun_color.rgb * (disc * 9.0 + pow(max(cs, 0.0), 900.0) * 1.2) * G.sun_dir.w;
    // clouds: cirrus high up, cumulus below it
    if (dir.y > 0.012) {
        let fade = smoothstep(0.012, 0.16, dir.y);
        let sunward = pow(max(cs, 0.0), 5.0);
        let ci = cirrus_density(dir.xz / (dir.y + 0.04) * 0.55) * (1.0 - 0.6 * G.quality.w);
        col = mix(col, G.sun_color.rgb * (0.16 + 0.5 * sunward) + G.amb_sky.rgb * 0.9 + G.amb_horizon.rgb * 0.5, ci * fade * 0.55);
        let uv = dir.xz / (dir.y + 0.09) * 1.25;
        let d = cloud_density(uv);
        if (d > 0.001) {
            // lit from the sun's side: denser towards the sun means this part lies in the cloud's own shade
            let step = normalize(sun.xz + vec2f(1e-4));
            let d2 = cloud_density(uv + step * 0.22);
            let d3 = cloud_density(uv + step * 0.55);
            let lit = saturate(0.6 + (d - d2) * 1.5 + (d - d3) * 0.7);
            // thick cloud is grey underneath; its thin rim glows where the sun stands behind it
            let base = 1.0 - 0.45 * smoothstep(0.55, 1.0, d);
            let rim = pow(max(cs, 0.0), 10.0) * smoothstep(0.75, 0.1, d) * 2.2;
            let bright = G.sun_color.rgb * (0.24 + 0.62 * sunward + rim) * lit + G.amb_sky.rgb * 0.85 + G.amb_horizon.rgb * 0.38;
            // under a closed sky the thick parts are slate, the thin parts let the light through
            let closed = G.weather.w;
            let dark = (G.amb_sky.rgb * 0.5 + G.amb_horizon.rgb * 0.32) * base * mix(1.0, 0.42 + 0.5 * smoothstep(0.9, 0.3, d), closed);
            let ccol = mix(dark, bright, lit) * mix(1.0, 0.74, G.weather.w);
            col = mix(col, ccol, saturate(d * 1.15) * fade * 0.94);
        }
    }
    return vec4f(col, 1.0);
}

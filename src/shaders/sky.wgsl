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
    let night = 1.0 - G.sun_dir.w;
    if (night > 0.02 && dir.y > -0.02) {
        // a northern summer night is never black: the afterglow lies along the north horizon all night
        let low = exp(-max(dir.y, 0.0) * 5.5);
        col += vec3f(0.030, 0.040, 0.050) * night * low * (0.25 + 0.75 * pow(max(-dir.z, 0.0), 2.0));
        // the town's lamps light the haze above it: a dull orange dome on that side of the sky
        let to_town = vec2f(43.0, 158.0) - G.cam_pos.xz;
        let td = length(to_town);
        let facing = pow(max(dot(normalize(dir.xz + vec2f(1e-5)), to_town / max(td, 1.0)), 0.0), 3.0);
        let dome = mix(facing * 220.0 / (td + 120.0), 0.75, 1.0 - smoothstep(30.0, 150.0, td));
        col += vec3f(1.0, 0.56, 0.24) * 0.034 * night * dome * exp(-max(dir.y, 0.0) * 4.0);
        // stars: soft dim points, a few of them bright, fewer towards the horizon haze
        let p = dir * 150.0;
        let ip = floor(p);
        let hs = hash13(ip);
        if (hs > 0.972) {
            let jit = vec3f(hash13(ip + 7.1), hash13(ip + 13.3), hash13(ip + 29.7)) - 0.5;
            let d = length(fract(p) - 0.5 - jit * 0.5);
            let mag = pow((hs - 0.972) / 0.028, 3.0);
            let twinkle = 0.8 + 0.2 * sin(G.cam_pos.w * (2.0 + hs * 40.0) + hs * 300.0);
            let tint = mix(vec3f(1.0, 0.86, 0.7), vec3f(0.75, 0.86, 1.0), hash13(ip + 3.3));
            col += tint * (0.035 + 0.3 * mag) * twinkle * smoothstep(0.2, 0.03, d) * night * smoothstep(0.02, 0.3, dir.y);
        }
    }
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

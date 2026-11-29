// Procedurally placed grass, ferns and flowers around the camera.
struct GOut {
    @builtin(position) @invariant pos: vec4f,
    @location(0) wp: vec3f,
    @location(1) uv: vec2f,
    @location(2) tint: vec4f,
    @location(3) n: vec3f,
    @location(4) dry: f32,
    @location(5) @interpolate(flat) layer: i32,
    @location(6) @interpolate(flat) fade: f32,
};

@vertex
fn vs(@location(0) v: vec4f, @builtin(instance_index) ii: u32) -> GOut {
    // two rings round the camera: plants one by one close by, and beyond them a coarser ring of
    // broad clumps that carries the sward out to the distance
    let n0 = u32(P.params.z);
    let ring = ii >= n0 * n0;
    var n = n0;
    var cell = P.params.w;
    var jj = ii;
    if (ring) {
        n = u32(P.params.x);
        cell = P.params.y;
        jj = ii - n0 * n0;
    }
    let ix = i32(jj % n) - i32(n / 2u);
    let iz = i32(jj / n) - i32(n / 2u);
    let cc = floor(P.cam_pos.xz / cell);
    let cid = cc + vec2f(f32(ix), f32(iz));
    let h = hash22(cid);
    let h2 = hash22(cid + vec2f(71.3, 17.9));
    let xz = (cid + h) * cell;
    let dist = distance(xz, P.cam_pos.xz);
    let R = f32(n) * 0.5 * cell;
    let uvw = world_uv(xz);
    let aux = textureSampleLevel(aux_tex, samp_clamp, uvw, 0.0);
    let sp = textureSampleLevel(splat_tex, samp_clamp, uvw, 0.0);
    let d = deform_at(xz, 1.0);
    let wat = textureSampleLevel(water_tex, samp_clamp, uvw, 0.0).r;
    let r_near = f32(n0) * 0.5 * P.params.w;
    var far = smoothstep(R * 0.22, R * 0.75, dist);
    var keep = mix(1.0, 0.2, far);
    var scale = 1.0;
    if (ring) {
        // the clumps grow in where the single plants thin out, and thin out themselves far away
        far = smoothstep(R * 0.5, R * 0.9, dist);
        keep = mix(1.0, 0.35, far);
        scale = smoothstep(r_near * 0.3, r_near * 0.42, dist);
    }
    // towards the edge of its ring a plant thins to nothing at full height: it is not seen to grow
    var fade = 1.0;
    if (ring) {
        fade = smoothstep(r_near * 0.4, r_near * 0.8, dist) * (1.0 - smoothstep(R * 0.72, R * 0.97, dist));
    }
    // the grassy crown between the wheel tracks grows its own low tufts
    let det = textureSampleLevel(detail_tex, samp_clamp, uvw, 0.0);
    let crown = smoothstep(0.25, 0.6, (det.g - 0.5) * 2.0);
    // leaf litter and moss leave the undergrowth thin
    let gdens = max(aux.b * (1.0 - 0.65 * det.b) * (1.0 - 0.5 * det.a), crown * 0.8);
    // nothing grows where the wheels run
    let trk = saturate((0.5 - det.g) * 2.4);
    // open ground carries a closed sward; under trees the cover stays broken
    let open_k = saturate(1.0 - (sp.a + (1.0 - aux.g) * 0.5) * 1.6);
    if (gdens * (1.0 - trk) < h2.y * mix(0.85, 0.5, open_k) + 0.1 || abs(xz.x) > HALF - 1.0 || abs(xz.y) > HALF - 1.0) {
        scale = 0.0;
    }
    // distant clumps thin out by shrinking away, never by popping
    if (ring) {
        scale *= smoothstep(0.0, 0.14, keep - h2.x);
    } else {
        // single plants: each has its own distance at which it is gone, and dissolves on the way there
        let gone = mix(0.5, 0.95, h2.x) * R;
        fade = 1.0 - smoothstep(gone * 0.72, gone, dist);
        if (fade <= 0.0) { scale = 0.0; }
    }
    scale *= 1.0 - smoothstep(-0.03, 0.02, wat - d);
    let flat = smoothstep(0.010, 0.035, -d);
    // plant type. Plants grow in patches: a slowly varying field decides what dominates here,
    // a per-plant roll decides the rest.
    let r = fract(h.x * 7.31 + h2.y * 3.17);
    let forest = sp.a + (1.0 - aux.g) * 0.5;
    let patch_a = vnoise(xz * 0.13 + vec2f(5.0, 19.0));
    let patch_b = vnoise(xz * 0.09 + vec2f(41.0, 3.0));
    let damp = saturate(aux.r * 1.4);
    var tile = vec2f(0.0, 0.0);
    var layer = 13;
    var w = 0.62;
    var hgt = 0.42;
    if (forest > 0.45) {
        if (r < 0.38) { tile = vec2f(0.0, 0.5); w = 0.85; hgt = 0.5; }                            // fern
        else if (r < 0.38 + 0.3 * smoothstep(0.45, 0.7, patch_a)) { layer = 33; tile = vec2f(0.0, 0.5); w = 0.5; hgt = 0.22; }   // low rosette
        else if (r < 0.9) { w = 0.42; hgt = 0.2; }                                                  // short tuft
        else { layer = 33; tile = vec2f(0.5, 0.5); w = 0.45; hgt = 0.45; }                        // wispy grass
    } else {
        // flowers and weeds grow in drifts, not everywhere
        let drift = vnoise(xz * 0.07 + vec2f(13.0, 7.0));
        let nettle = smoothstep(0.58, 0.74, patch_b) * (0.4 + 0.6 * damp);
        let parsley = smoothstep(0.7, 0.86, patch_a) * (1.0 - nettle);
        let wisp = smoothstep(0.35, 0.15, patch_a);
        let seedy = smoothstep(0.4, 0.7, vnoise(xz * 0.05 + vec2f(77.0, 23.0)));
        let daisies = smoothstep(0.62, 0.8, vnoise(xz * 0.16 + vec2f(1.0, 55.0)));
        let poppies = smoothstep(0.7, 0.85, vnoise(xz * 0.12 + vec2f(63.0, 9.0)));
        let fl = fract(h2.x * 11.3 + h.y * 5.9);
        if (r < 0.56) {
            // the sward itself: blades right across the card, cards wider than their spacing
            layer = 34; w = 0.74; hgt = 0.4;
            if (fl < seedy * 0.7) { tile = vec2f(0.5, 0.0); hgt = 0.47; }
            if (fl > 1.0 - 0.3 * daisies) { tile = vec2f(0.0, 0.5); hgt = 0.5; }
            else if (fl > 1.0 - 0.3 * daisies - 0.22 * poppies) { tile = vec2f(0.5, 0.5); hgt = 0.52; }
        }
        else if (r < 0.62) { w = 0.5; hgt = 0.27; }                                                 // meadow tuft
        else if (r < 0.62 + 0.1 * wisp + 0.03) { layer = 33; tile = vec2f(0.5, 0.5); w = 0.5; hgt = 0.5; }   // wispy bent grass
        else if (r < 0.78) { layer = 33; tile = vec2f(0.0, 0.5); w = 0.48; hgt = 0.2; }           // rosette, buttercups, clover
        else if (r < 0.78 + 0.2 * nettle) { layer = 33; tile = vec2f(0.0, 0.0); w = 0.5; hgt = 0.7; }          // nettles
        else if (r < 0.78 + 0.2 * nettle + 0.08 * parsley) { layer = 33; tile = vec2f(0.5, 0.0); w = 0.5; hgt = 0.95; }  // cow parsley
        else if (r < 0.93) { tile = vec2f(0.5, 0.0); w = 0.5; hgt = 0.5; }                        // grass in seed
        else if (r < 0.93 + 0.07 * smoothstep(0.55, 0.75, drift)) { tile = vec2f(0.5, 0.5); w = 0.5; hgt = 0.85; }      // fireweed
        else { w = 0.55; hgt = 0.3; }
    }
    if (crown > 0.3 && aux.b < 0.5) { layer = 34; tile = vec2f(0.5, 0.0); w = 0.4; hgt = 0.11 + 0.08 * h2.x; if (h2.y > 0.55) { hgt = 0.0; } }
    // stands of tall, dry, straw-coloured grass: along the roadsides and in drifts across the open ground
    let roadside = smoothstep(0.02, 0.3, aux.a) * (1.0 - smoothstep(0.5, 0.9, aux.a));
    let dryk = saturate(smoothstep(0.6, 0.8, vnoise(xz * 0.06 + vec2f(3.0, 41.0))) * (1.0 - saturate(forest * 1.6)) + roadside * step(0.55, h.x) * smoothstep(0.35, 0.6, vnoise(xz * 0.11 + vec2f(17.0, 5.0)))) * (1.0 - crown);
    if (dryk > 0.5 && forest <= 0.45) {
        layer = 13;
        tile = vec2f(0.5, 0.0);
        w = 0.5;
        hgt = 0.7 + 0.4 * h2.x;
        // a dry stand is not one plant either: some of it is thin bent grass
        if (r > 0.75) { layer = 33; tile = vec2f(0.5, 0.5); hgt = 0.55 + 0.3 * h2.x; }
        else if (r > 0.35) { layer = 34; tile = vec2f(0.5, 0.0); w = 0.74; hgt = 0.6 + 0.3 * h2.x; }
    }
    let sv = 0.7 + 0.6 * h2.x / max(keep, 0.2) * keep;
    w *= sv * mix(1.0, 1.7, far) * scale * (1.0 - flat * 0.55);
    if (ring) {
        // (the sward cards are filled edge to edge and would show as rectangles at this size)
        if (layer == 34) { layer = 13; tile = vec2f(select(0.0, 0.5, dryk > 0.5 || tile.x > 0.25), 0.0); }
        w *= cell / P.params.w * 0.62;
        hgt *= 1.3;
    }
    // no two plants the same size: a few are half as tall, a few half as tall again
    let size_v = 0.6 + 0.75 * h.y * h.y + 0.25 * step(0.9, h2.y);
    hgt *= size_v * scale * (0.55 + 0.45 * gdens);
    w *= 0.8 + 0.3 * size_v;
    let ang = h.y * 6.283 + v.z * 1.5708;
    let dirx = vec2f(cos(ang), sin(ang));
    let y0 = base_height(xz) + d - 0.02;
    let t = G.wind.w;
    let wind = sin(t * 1.7 + xz.x * 0.33 + xz.y * 0.27) * 0.6 + sin(t * 4.1 + xz.x * 1.3 + xz.y * 0.9) * 0.25;
    let bend = (wind * 0.16 * G.wind.z + 0.05 + flat * 0.25) * v.y * v.y * hgt;
    // each plant leans its own way
    let lean = (h2 - 0.5) * 0.5 * hgt * v.y * v.y;
    var p = vec3f(xz.x + dirx.x * v.x * w + lean.x, y0 + v.y * hgt * (1.0 - flat * 0.86), xz.y + dirx.y * v.x * w + lean.y);
    p += vec3f(G.wind.x, 0.0, G.wind.y) * bend;
    var o: GOut;
    o.wp = p;
    o.pos = P.view_proj * vec4f(p, 1.0);
    // half of them are mirror images
    let mx = mix(v.x, -v.x, step(0.5, fract(h.x * 13.7)));
    o.uv = tile + vec2f(0.004) + vec2f(mx + 0.5, 1.0 - v.y) * 0.492;
    o.layer = layer;
    o.fade = fade;
    // colour drifts across the ground: lush dark green in the damp, yellower on dry rises, and every
    // plant a little different from its neighbour
    let g = 0.72 + 0.5 * h2.y;
    let hue_n = vnoise(xz * 0.21 + vec2f(9.0, 27.0)) * 0.6 + vnoise(xz * 0.9) * 0.4;
    let warm = mix(vec3f(0.82, 1.0, 0.8), vec3f(1.22, 1.06, 0.62), smoothstep(0.3, 0.75, hue_n) * (1.0 - damp * 0.7));
    let dry = step(0.86, h2.x) * 0.12;
    // dark down among the roots, bright at the tips
    let root = mix(0.42, 1.0, smoothstep(0.0, 0.7, v.y));
    o.tint = vec4f(vec3f(g + dry, g, g * 0.9 - dry * 0.3) * warm * mix(1.0, 0.8, damp) * root, mix(0.45, 1.0, v.y));
    // dry stands keep a little green at the foot
    o.dry = dryk * (0.45 + 0.55 * v.y);
    // lit as part of the ground it grows on, not as a flat card
    o.n = normalize(vec3f(-dirx.y, 0.0, dirx.x) * 0.1 + vec3f(0.0, 1.0, 0.0));
    return o;
}

fn galpha(in: GOut) -> f32 {
    let a = textureSample(tex_albedo, samp_repeat, in.uv, in.layer).a;
    // (blades right against the lens thin out: a card filling half the screen is a card, not grass)
    return saturate((a - 0.4) / max(fwidth(a), 0.03) + 0.5) * smoothstep(0.34, 0.42, distance(G.cam_pos.xyz, in.wp)) * in.fade;
}

@fragment
fn fs_depth(in: GOut) -> @location(0) vec4f {
    let a = galpha(in);
    if (a < 0.1) { discard; }
    return vec4f(0.0, 0.0, 0.0, a);
}

@fragment
fn fs(in: GOut) -> @location(0) vec4f {
    let a = galpha(in);
    if (a < 0.1) { discard; }
    let tex = textureSample(tex_albedo, samp_repeat, in.uv, in.layer);
    let aux = textureSampleLevel(aux_tex, samp_clamp, world_uv(in.wp.xz), 0.0);
    var s: Surf;
    // sun-bleached straw: the blade keeps its shading but not its green
    let straw = vec3f(0.36, 0.27, 0.13) * clamp(luma(tex.rgb) * 5.0, 0.45, 1.2) * (0.5 + 0.55 * in.tint.g);
    // not every blade in a dry stand has died back: straw and green are mixed blade by blade
    let blade = vnoise(vec2f(in.uv.x * 90.0, in.uv.y * 6.0) + in.wp.xz * 3.0);
    var alb = mix(tex.rgb * in.tint.rgb, straw, in.dry * smoothstep(0.25, 0.6, blade + in.dry * 0.25));
    // under cloud and in the wet everything is duller and darker
    alb = mix(vec3f(luma(alb)), alb, 1.0 - 0.28 * G.weather.w) * (1.0 - 0.3 * G.weather.y);
    // (sunlit grass is olive, not neon)
    s.albedo = mix(vec3f(luma(alb)), alb, 0.8);
    s.n = normalize(in.n);
    s.rough = mix(0.78, 0.4, G.weather.y);
    s.metal = 0.0;
    s.ao = in.tint.a;
    s.sky_vis = aux.g;
    s.translucency = 0.5;
    s.clearcoat = 0.0;
    return vec4f(shade(s, in.wp, in.pos.xy), a);
}

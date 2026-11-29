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

// One kind of plant: its sheet, its tile on the sheet (the old sheets hold 2 x 2, the new ones 4 x 4),
// its width and height in metres.
struct Plant { layer: i32, tile: vec2f, tsz: f32, w: f32, h: f32 };
fn p_old(layer: i32, tx: f32, ty: f32, w: f32, h: f32) -> Plant { return Plant(layer, vec2f(tx, ty), 0.5, w, h); }
fn p_a(i: i32, w: f32, h: f32) -> Plant { return Plant(55, vec2f(f32(i % 4), f32(i / 4)) * 0.25, 0.25, w, h); }
fn p_b(i: i32, w: f32, h: f32) -> Plant { return Plant(56, vec2f(f32(i % 4), f32(i / 4)) * 0.25, 0.25, w, h); }
// Takes the next `share` of the unit interval; true if the roll `r` falls in it.
fn pick(r: f32, c: ptr<function, f32>, share: f32) -> bool {
    let lo = *c;
    *c = lo + max(share, 0.0);
    return r >= lo && r < *c;
}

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
    let flat = smoothstep(0.010, 0.035, -d);
    // plant type. Plants grow in patches, and the patches differ at every scale: a slow field says what
    // kind of ground this stretch is (grazed-short, tall meadow, rank weeds), faster ones lay drifts of
    // single species over it, and a roll per plant decides the rest.
    let r = fract(h.x * 7.31 + h2.y * 3.17);
    let rv = fract(h.y * 9.73 + h2.x * 5.41);
    let forest = sp.a + (1.0 - aux.g) * 0.5;
    let patch_a = vnoise(xz * 0.13 + vec2f(5.0, 19.0));
    let patch_b = vnoise(xz * 0.09 + vec2f(41.0, 3.0));
    let big = vnoise(xz * 0.023 + vec2f(31.0, 57.0));
    let mid = vnoise(xz * 0.052 + vec2f(3.0, 88.0));
    let herb = vnoise(xz * 0.105 + vec2f(67.0, 29.0));
    let damp = saturate(aux.r * 1.4);
    let lawn = smoothstep(0.46, 0.3, big);
    let rough = smoothstep(0.56, 0.72, big);
    // settled ground: the town's verges and the village yards are trodden, and grow what follows people
    let tq = abs(xz - vec2f(43.0, 158.0)) - vec2f(56.0, 24.0);
    let town = 1.0 - smoothstep(0.0, 14.0, max(tq.x, tq.y));
    let yard = max(town, 1.0 - smoothstep(24.0, 42.0, distance(xz, vec2f(-122.0, 118.0))));
    let road_k = saturate(aux.a * 3.0);
    // the water's edge, a hand above the water to a hand below it; and ground that is merely wet
    let wl = wat - d;
    // (in stands with gaps between them, not as a hedge along the whole river)
    let bank = smoothstep(-0.6, -0.22, wl) * (0.25 + 0.75 * smoothstep(0.3, 0.5, mid)) * (1.0 - road_k) * (1.0 - trk) * (1.0 - saturate(sp.g * 3.0));
    let ditch = saturate(damp * 1.3 - 0.35) * (1.0 - road_k);
    let aquatic = bank > 0.25 + 0.5 * rv && forest <= 0.6;
    if (aquatic && bank > h2.y * 0.8 && abs(xz.x) < HALF - 1.0 && abs(xz.y) < HALF - 1.0) {
        // (the map sows no grass this near the river: reeds make their own stand)
        scale = select(1.0, smoothstep(r_near * 0.3, r_near * 0.42, dist) * smoothstep(0.0, 0.14, keep - h2.x), ring);
        if (!ring && fade <= 0.0) { scale = 0.0; }
    }
    scale *= 1.0 - smoothstep(select(-0.03, 0.2, aquatic), select(0.02, 0.34, aquatic), wl);
    // trodden bare: nothing much grows where people and wheels turn
    let bare = smoothstep(0.6, 0.72, vnoise(xz * 0.19 + vec2f(91.0, 13.0))) * max(yard, road_k * 0.8);
    if (bare > 0.5 && h2.y > 0.12) { scale = 0.0; }
    var c = 0.0;
    var pl = p_old(34, 0.0, 0.0, 0.74, 0.4);
    if (aquatic) {
        pl = p_b(2, 0.5, 0.6);                                                                  // rushes
        if (pick(r, &c, 0.08 + 0.42 * smoothstep(0.4, 0.65, patch_a))) { pl = p_b(0, 0.9, 1.65); }   // reeds, in stands
        if (pick(r, &c, 0.06 + 0.4 * smoothstep(0.5, 0.75, patch_b))) { pl = p_b(1, 0.8, 1.35); }   // cattail
        if (pick(r, &c, 0.12)) { pl = p_a(3, 0.6, 0.42); }                                      // sedge
        if (pick(r, &c, 0.06)) { pl = p_b(7, 0.6, 0.8); }                                       // yellow flag
        if (pick(r, &c, 0.05)) { pl = p_b(4, 0.5, 0.3); }                                       // marsh marigold
        if (pick(r, &c, 0.05)) { pl = p_b(6, 0.6, 1.0); }                                       // loosestrife
        if (pick(r, &c, 0.04)) { pl = p_b(5, 0.6, 0.9); }                                       // meadowsweet
        if (pick(r, &c, 0.04)) { pl = p_b(9, 0.9, 1.2); }                                       // willow shoots
    } else if (forest > 0.45) {
        let bil = smoothstep(0.5, 0.7, patch_b);
        let edge = 1.0 - smoothstep(0.55, 0.95, forest);
        pl = p_old(13, 0.0, 0.0, 0.42, 0.2);                                                    // short tuft
        if (pick(r, &c, 0.3 * (1.0 - 0.6 * bil))) { pl = p_old(13, 0.0, 0.5, 0.85, 0.5); }      // fern
        if (pick(r, &c, 0.5 * bil)) { pl = p_b(12, 0.55, 0.3); }                                // bilberry carpets
        if (pick(r, &c, 0.24 * smoothstep(0.45, 0.7, patch_a))) { pl = p_old(33, 0.0, 0.5, 0.5, 0.22); }   // low rosette
        if (pick(r, &c, 0.04 + 0.16 * smoothstep(0.5, 0.7, herb))) { pl = p_b(13, 0.5, 0.13); } // wood sorrel
        if (pick(r, &c, 0.16 * damp)) { pl = p_b(3, 0.45, 0.42); }                              // horsetail
        if (pick(r, &c, 0.08)) { pl = p_old(33, 0.5, 0.5, 0.45, 0.45); }                        // wispy grass
        if (pick(r, &c, 0.05)) { pl = p_a(0, 0.5, 0.24); }                                      // fescue
        if (pick(r, &c, 0.02)) { pl = p_b(11, 0.7, 0.8); }                                      // spruce seedling
        if (pick(r, &c, 0.07 * edge)) { pl = p_b(select(8, 10, rv > 0.5), 0.9, 1.2); }          // birch and aspen saplings at the edge
        if (pick(r, &c, 0.03)) { pl = p_b(14, 0.5, 0.6); }                                      // last year's stalks
    } else {
        // flowers and weeds grow in drifts, not everywhere
        let drift = vnoise(xz * 0.07 + vec2f(13.0, 7.0));
        let nettle = smoothstep(0.58, 0.74, patch_b) * (0.4 + 0.6 * max(damp, yard));
        let parsley = smoothstep(0.7, 0.86, patch_a) * (1.0 - nettle);
        let wisp = smoothstep(0.35, 0.15, patch_a);
        let seedy = smoothstep(0.4, 0.7, vnoise(xz * 0.05 + vec2f(77.0, 23.0)));
        let daisies = smoothstep(0.62, 0.8, vnoise(xz * 0.16 + vec2f(1.0, 55.0)));
        let poppies = smoothstep(0.7, 0.85, vnoise(xz * 0.12 + vec2f(63.0, 9.0)));
        let fl = fract(h2.x * 11.3 + h.y * 5.9);
        let wild = 1.0 - 0.75 * yard;
        let tall = 1.0 - lawn;
        // the sward itself: blades right across the card, cards wider than their spacing
        if (fl < seedy * 0.7 * tall) { pl = p_old(34, 0.5, 0.0, 0.74, 0.47); }
        if (fl > 1.0 - 0.3 * daisies) { pl = p_old(34, 0.0, 0.5, 0.74, 0.5); }
        else if (fl > 1.0 - 0.3 * daisies - 0.22 * poppies * wild) { pl = p_old(34, 0.5, 0.5, 0.74, 0.52); }
        // what follows people
        if (pick(r, &c, 0.15 * yard + 0.06 * lawn)) { pl = p_a(4, 0.34, 0.2); }                 // plantain
        if (pick(r, &c, 0.1 * yard + 0.04 * lawn + 0.02 + 0.1 * smoothstep(0.62, 0.8, herb))) { pl = p_a(5, 0.34, 0.24); }   // dandelions
        if (pick(r, &c, (0.1 * yard + 0.16 * lawn) * smoothstep(0.3, 0.55, drift))) { pl = p_a(6, 0.45, 0.16); }             // white clover
        if (pick(r, &c, 0.09 * yard * smoothstep(0.3, 0.6, mid) + 0.1 * smoothstep(0.7, 0.85, mid))) { pl = p_a(14, 0.45, 0.34); }   // chamomile
        if (pick(r, &c, 0.07 * yard)) { pl = p_b(15, 0.5, 0.5); }                               // goosefoot
        if (pick(r, &c, (0.1 * yard + 0.05 * rough) * smoothstep(0.45, 0.7, patch_b))) { pl = p_a(11, 0.9, 0.7); }           // burdock
        // wet ground
        if (pick(r, &c, 0.22 * ditch)) { pl = p_b(2, 0.5, 0.6); }                               // rushes
        if (pick(r, &c, 0.14 * ditch)) { pl = p_a(3, 0.6, 0.42); }                              // sedge
        if (pick(r, &c, 0.1 * ditch * smoothstep(0.4, 0.6, herb))) { pl = p_b(5, 0.6, 0.9); }   // meadowsweet
        if (pick(r, &c, 0.07 * ditch)) { pl = p_b(3, 0.45, 0.42); }                             // horsetail
        if (pick(r, &c, 0.05 * ditch)) { pl = p_b(6, 0.6, 1.0); }                               // loosestrife
        if (pick(r, &c, 0.03 * ditch)) { pl = p_b(9, 0.9, 1.2); }                               // willow shoots
        // grasses of other kinds
        if (pick(r, &c, 0.09 * seedy * tall)) { pl = p_a(1, 0.5, 0.62); }                       // timothy
        if (pick(r, &c, 0.09 * (1.0 - seedy) * tall * wild)) { pl = p_a(2, 0.55, 0.66); }       // cocksfoot
        if (pick(r, &c, 0.12 * lawn + 0.03)) { pl = p_a(0, 0.5, 0.24); }                        // fescue
        if (pick(r, &c, 0.05)) { pl = p_old(13, 0.0, 0.0, 0.5, 0.27); }                         // meadow tuft
        if (pick(r, &c, 0.08 * wisp + 0.02)) { pl = p_old(33, 0.5, 0.5, 0.5, 0.5); }            // wispy bent grass
        if (pick(r, &c, 0.06 * tall)) { pl = p_old(13, 0.5, 0.0, 0.5, 0.5); }                   // grass in seed
        // herbs of the meadow, each in its own drifts
        if (pick(r, &c, 0.07)) { pl = p_old(33, 0.0, 0.5, 0.48, 0.2); }                         // rosette, buttercups
        if (pick(r, &c, 0.12 * smoothstep(0.55, 0.72, mid) * wild)) { pl = p_a(7, 0.45, 0.3); } // red clover
        if (pick(r, &c, 0.1 * smoothstep(0.3, 0.16, herb) * wild)) { pl = p_a(8, 0.45, 0.5); }  // yarrow
        if (pick(r, &c, 0.1 * smoothstep(0.34, 0.2, mid) * tall)) { pl = p_a(12, 0.5, 0.75); }  // tansy
        if (pick(r, &c, 0.08 * smoothstep(0.34, 0.2, patch_b) * wild)) { pl = p_a(13, 0.5, 0.5); }   // cornflower, bellflower
        if (pick(r, &c, 0.2 * nettle)) { pl = p_old(33, 0.0, 0.0, 0.5, 0.7); }                  // nettles
        if (pick(r, &c, 0.08 * parsley)) { pl = p_old(33, 0.5, 0.0, 0.5, 0.95); }               // cow parsley
        if (pick(r, &c, 0.07 * smoothstep(0.55, 0.75, drift) * wild)) { pl = p_old(13, 0.5, 0.5, 0.5, 0.85); }   // fireweed
        // rank ground
        if (pick(r, &c, 0.09 * rough * wild)) { pl = p_a(9, 0.5, 0.8); }                        // thistles
        if (pick(r, &c, 0.09 * rough + 0.05 * yard * smoothstep(0.5, 0.7, patch_a))) { pl = p_a(15, 0.6, 1.0); }   // mugwort
        if (pick(r, &c, 0.06 * rough + 0.05 * damp)) { pl = p_a(10, 0.6, 0.75); }               // dock
        if (pick(r, &c, 0.05 * rough)) { pl = p_b(14, 0.5, 0.8); }                              // last year's stalks
        // young trees come up where the forest is near
        if (pick(r, &c, 0.05 * smoothstep(0.15, 0.4, forest) * wild)) { pl = p_b(select(8, 9, rv > 0.6), 0.9, 1.25); }
        // a mown-looking strip: the town's verges are kept short
        pl.h *= mix(1.0, 0.55, town * smoothstep(0.3, 0.5, mid));
    }
    if (crown > 0.3 && aux.b < 0.5) { pl = p_old(34, 0.5, 0.0, 0.4, 0.11 + 0.08 * h2.x); if (h2.y > 0.55) { pl.h = 0.0; } }
    // stands of tall, dry, straw-coloured grass: along the roadsides and in drifts across the open ground
    let roadside = smoothstep(0.02, 0.3, aux.a) * (1.0 - smoothstep(0.5, 0.9, aux.a));
    let dryk = saturate(smoothstep(0.6, 0.8, vnoise(xz * 0.06 + vec2f(3.0, 41.0))) * (1.0 - saturate(forest * 1.6)) + roadside * step(0.55, h.x) * smoothstep(0.35, 0.6, vnoise(xz * 0.11 + vec2f(17.0, 5.0)))) * (1.0 - crown) * (1.0 - 0.8 * yard) * select(1.0, 0.0, aquatic);
    if (dryk > 0.5 && forest <= 0.45) {
        pl = p_old(13, 0.5, 0.0, 0.5, 0.7 + 0.4 * h2.x);
        // a dry stand is not one plant either: some of it is thin bent grass, some last year's stalks
        if (r > 0.92) { pl = p_b(14, 0.5, 0.8); }
        else if (r > 0.75) { pl = p_old(33, 0.5, 0.5, 0.5, 0.55 + 0.3 * h2.x); }
        else if (r > 0.35) { pl = p_old(34, 0.5, 0.0, 0.74, 0.6 + 0.3 * h2.x); }
    }
    var layer = pl.layer;
    var tile = pl.tile;
    var w = pl.w;
    var hgt = pl.h;
    let sv = 0.7 + 0.6 * h2.x / max(keep, 0.2) * keep;
    w *= sv * mix(1.0, 1.7, far) * scale * (1.0 - flat * 0.55);
    if (ring) {
        // (the sward cards are filled edge to edge and would show as rectangles at this size)
        if (layer == 34) { layer = 13; tile = vec2f(select(0.0, 0.5, dryk > 0.5 || tile.x > 0.25), 0.0); }
        // (ground-hugging plants would be stretched into green sheets: out there they are tufts)
        if (pl.tsz < 0.4 && pl.h < 0.26) { layer = 13; tile = vec2f(0.0, 0.0); pl.tsz = 0.5; }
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
    o.uv = tile + vec2f(0.008 * pl.tsz) + vec2f(mx + 0.5, 1.0 - v.y) * (0.984 * pl.tsz);
    o.layer = layer;
    o.fade = fade;
    // colour drifts across the ground: lush dark green in the damp, yellower on dry rises, and every
    // plant a little different from its neighbour
    let g = 0.72 + 0.5 * h2.y;
    let hue_n = vnoise(xz * 0.21 + vec2f(9.0, 27.0)) * 0.6 + vnoise(xz * 0.9) * 0.4;
    let warm = mix(vec3f(0.82, 1.0, 0.8), vec3f(1.22, 1.06, 0.62), smoothstep(0.3, 0.75, hue_n) * (1.0 - damp * 0.7));
    let dry = step(0.86, h2.x) * 0.12;
    let hj = (rv - 0.5) * 0.22;
    // dark down among the roots, bright at the tips
    let root = mix(0.42, 1.0, smoothstep(0.0, 0.7, v.y));
    o.tint = vec4f(vec3f(g + dry + hj * g, g, g * (0.9 - hj) - dry * 0.3) * warm * mix(1.0, 0.8, damp) * root, mix(0.45, 1.0, v.y));
    // (reeds and rushes are a dull, dark green beside the meadow)
    if (aquatic) { o.tint = vec4f(o.tint.rgb * vec3f(0.6, 0.7, 0.6), o.tint.a); }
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

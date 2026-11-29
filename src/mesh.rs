//! Procedural mesh construction toolkit.
#![allow(dead_code)]
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4, Vec2, Vec3};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable, Debug)]
pub struct Vertex {
    pub pos: [f32; 3],
    pub nrm: [f32; 3],
    pub uv: [f32; 2],
    /// rgb tint (linear multiplier), a = baked ambient occlusion
    pub color: [u8; 4],
    /// [texture layer, shading model, wind weight, roughness override (0 = from texture)]
    pub params: [u8; 4],
}

// Shading models (must match mesh.wgsl)
pub const M_DEFAULT: u8 = 0;
pub const M_METAL: u8 = 1;
pub const M_PAINT: u8 = 2;
pub const M_GLASS: u8 = 3;
pub const M_EMISSIVE: u8 = 4;
pub const M_FOLIAGE: u8 = 5;
pub const M_RUBBER: u8 = 6;
pub const M_LAMP_HEAD: u8 = 7;
pub const M_LAMP_TAIL: u8 = 8;
/// the inside of a room seen through a window: glows warm when the lamps are lit
pub const M_ROOM: u8 = 9;
/// the town's asphalt: uv = metres along and across the street / 4.04, colour = (edge, centre line, -, wholeness)
pub const M_STREET: u8 = 10;

#[derive(Default, Clone)]
pub struct Mesh {
    pub verts: Vec<Vertex>,
    pub idx: Vec<u32>,
}

impl Mesh {
    pub fn bounds(&self) -> (Vec3, f32) {
        let mut lo = Vec3::splat(1e9);
        let mut hi = Vec3::splat(-1e9);
        for v in &self.verts {
            let p = Vec3::from(v.pos);
            lo = lo.min(p);
            hi = hi.max(p);
        }
        let c = (lo + hi) * 0.5;
        let mut r = 0.0f32;
        for v in &self.verts {
            r = r.max((Vec3::from(v.pos) - c).length());
        }
        (c, r)
    }
}

pub fn rgb(r: f32, g: f32, b: f32) -> [u8; 4] {
    [(r.clamp(0.0, 1.0) * 255.0) as u8, (g.clamp(0.0, 1.0) * 255.0) as u8, (b.clamp(0.0, 1.0) * 255.0) as u8, 255]
}

pub struct MeshBuilder {
    pub mesh: Mesh,
    pub xf: Mat4,
    nxf: Mat3,
    pub col: [u8; 4],
    pub layer: u8,
    pub model: u8,
    pub wind: u8,
    pub rough: u8,
    pub uv_scale: f32,
    /// added to every texture coordinate (after scaling): gives repeated parts different pieces of a texture
    pub uv_off: Vec2,
    /// every round primitive (cylinder, lathe, tube, ellipsoid) gets this many times the sides asked for
    pub detail: usize,
}

impl Default for MeshBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl MeshBuilder {
    pub fn new() -> Self {
        MeshBuilder { mesh: Mesh::default(), xf: Mat4::IDENTITY, nxf: Mat3::IDENTITY, col: [255; 4], layer: 0, model: 0, wind: 0, rough: 0, uv_scale: 1.0, uv_off: Vec2::ZERO, detail: 2 }
    }
    pub fn finish(self) -> Mesh {
        self.mesh
    }
    /// Set material state: texture layer, shading model, tint, roughness override (0..1, 0 = texture).
    pub fn mat(&mut self, layer: u8, model: u8, col: [u8; 4], rough: f32) -> &mut Self {
        self.layer = layer;
        self.model = model;
        self.col = col;
        self.rough = (rough.clamp(0.0, 1.0) * 255.0) as u8;
        self
    }
    pub fn set_xf(&mut self, m: Mat4) {
        self.xf = m;
        self.nxf = Mat3::from_mat4(m).inverse().transpose();
    }
    /// Run `f` with `m` multiplied onto the current transform.
    pub fn with(&mut self, m: Mat4, f: impl FnOnce(&mut Self)) {
        let old = self.xf;
        self.set_xf(old * m);
        f(self);
        self.set_xf(old);
    }
    #[inline]
    pub fn v(&mut self, p: Vec3, n: Vec3, uv: Vec2) -> u32 {
        let wp = self.xf.transform_point3(p);
        let wn = (self.nxf * n).normalize_or_zero();
        self.mesh.verts.push(Vertex { pos: wp.into(), nrm: wn.into(), uv: (uv * self.uv_scale + self.uv_off).into(), color: self.col, params: [self.layer, self.model, self.wind, self.rough] });
        self.mesh.verts.len() as u32 - 1
    }
    #[inline]
    pub fn tri(&mut self, a: u32, b: u32, c: u32) {
        self.mesh.idx.extend_from_slice(&[a, b, c]);
    }
    #[inline]
    pub fn quad_idx(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.mesh.idx.extend_from_slice(&[a, b, c, a, c, d]);
    }
    /// Flat quad, counter-clockwise when seen from the front.
    pub fn quad(&mut self, p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3) {
        let n = (p1 - p0).cross(p3 - p0).normalize_or_zero();
        let w = (p1 - p0).length();
        let h = (p3 - p0).length();
        let a = self.v(p0, n, Vec2::new(0.0, 0.0));
        let b = self.v(p1, n, Vec2::new(w, 0.0));
        let c = self.v(p2, n, Vec2::new(w, h));
        let d = self.v(p3, n, Vec2::new(0.0, h));
        self.quad_idx(a, b, c, d);
    }
    /// Quad with explicit normal and uv rectangle (for foliage cards).
    pub fn card(&mut self, p0: Vec3, p1: Vec3, p2: Vec3, p3: Vec3, n: Vec3, uv0: Vec2, uv1: Vec2) {
        let a = self.v(p0, n, Vec2::new(uv0.x, uv1.y));
        let b = self.v(p1, n, Vec2::new(uv1.x, uv1.y));
        let c = self.v(p2, n, Vec2::new(uv1.x, uv0.y));
        let d = self.v(p3, n, Vec2::new(uv0.x, uv0.y));
        self.quad_idx(a, b, c, d);
    }
    /// Parametric surface over u,v in [0,1] with smooth normals. Winding: normal = dP/du x dP/dv (flipped if `flip`).
    pub fn grid(&mut self, nu: usize, nv: usize, flip: bool, f: impl Fn(f32, f32) -> Vec3, uvf: impl Fn(f32, f32) -> Vec2) {
        let base = self.mesh.verts.len() as u32;
        let e = 1e-3;
        for j in 0..=nv {
            for i in 0..=nu {
                let u = i as f32 / nu as f32;
                let v = j as f32 / nv as f32;
                let p = f(u, v);
                let du = f((u + e).min(1.0), v) - f((u - e).max(0.0), v);
                let dv = f(u, (v + e).min(1.0)) - f(u, (v - e).max(0.0));
                let mut n = du.cross(dv).normalize_or_zero();
                if flip {
                    n = -n;
                }
                self.v(p, n, uvf(u, v));
            }
        }
        let w = nu as u32 + 1;
        for j in 0..nv as u32 {
            for i in 0..nu as u32 {
                let a = base + j * w + i;
                let (b, c, d) = (a + 1, a + w + 1, a + w);
                if flip {
                    self.quad_idx(a, d, c, b);
                } else {
                    self.quad_idx(a, b, c, d);
                }
            }
        }
    }
    /// Sharp-edged box.
    pub fn boxx(&mut self, c: Vec3, h: Vec3) {
        let p = |x: f32, y: f32, z: f32| c + Vec3::new(x * h.x, y * h.y, z * h.z);
        self.quad(p(1., -1., 1.), p(1., -1., -1.), p(1., 1., -1.), p(1., 1., 1.)); // +x
        self.quad(p(-1., -1., -1.), p(-1., -1., 1.), p(-1., 1., 1.), p(-1., 1., -1.)); // -x
        self.quad(p(-1., 1., 1.), p(1., 1., 1.), p(1., 1., -1.), p(-1., 1., -1.)); // +y
        self.quad(p(-1., -1., -1.), p(1., -1., -1.), p(1., -1., 1.), p(-1., -1., 1.)); // -y
        self.quad(p(-1., -1., 1.), p(1., -1., 1.), p(1., 1., 1.), p(-1., 1., 1.)); // +z
        self.quad(p(1., -1., -1.), p(-1., -1., -1.), p(-1., 1., -1.), p(1., 1., -1.)); // -z
    }
    /// Box with rounded edges (radius r) and smooth normals.
    pub fn rbox(&mut self, c: Vec3, h: Vec3, r: f32) {
        let r = r.min(h.x.min(h.y).min(h.z) * 0.98).max(1e-4);
        let coords = |hh: f32| -> [f32; 6] {
            let i = hh - r;
            let m = i + r * 0.4142;
            [-hh, -m, -i, i, m, hh]
        };
        let inner = h - Vec3::splat(r);
        // each face: axis a (normal), axes b, c
        let faces: [(usize, f32, usize, usize); 6] = [(0, 1.0, 2, 1), (0, -1.0, 1, 2), (1, 1.0, 0, 2), (1, -1.0, 2, 0), (2, 1.0, 1, 0), (2, -1.0, 0, 1)];
        for (a, sgn, b, cc) in faces {
            let cb = coords(h[b]);
            let ccs = coords(h[cc]);
            let base = self.mesh.verts.len() as u32;
            for j in 0..6 {
                for i in 0..6 {
                    let mut p = Vec3::ZERO;
                    p[a] = sgn * h[a];
                    p[b] = cb[i];
                    p[cc] = ccs[j];
                    let q = p.clamp(-inner, inner);
                    let n = (p - q).normalize_or_zero();
                    let pos = q + n * r;
                    self.v(c + pos, n, Vec2::new(cb[i] + h[b], ccs[j] + h[cc]));
                }
            }
            // winding: (b x c) should point along sgn*a
            let mut eb = Vec3::ZERO;
            eb[b] = 1.0;
            let mut ec = Vec3::ZERO;
            ec[cc] = 1.0;
            let mut ea = Vec3::ZERO;
            ea[a] = sgn;
            let ccw = eb.cross(ec).dot(ea) > 0.0;
            for j in 0..5u32 {
                for i in 0..5u32 {
                    let v0 = base + j * 6 + i;
                    let (v1, v2, v3) = (v0 + 1, v0 + 7, v0 + 6);
                    if ccw {
                        self.quad_idx(v0, v1, v2, v3);
                    } else {
                        self.quad_idx(v0, v3, v2, v1);
                    }
                }
            }
        }
    }
    /// Cylinder / cone frustum between two points.
    pub fn cyl(&mut self, a: Vec3, b: Vec3, ra: f32, rb: f32, segs: usize, cap_a: bool, cap_b: bool) {
        let segs = segs * self.detail;
        let axis = (b - a).normalize_or_zero();
        let len = (b - a).length();
        let t = if axis.y.abs() < 0.95 { Vec3::Y.cross(axis).normalize() } else { Vec3::X.cross(axis).normalize() };
        let bt = axis.cross(t);
        let slope = (ra - rb) / len.max(1e-6);
        let base = self.mesh.verts.len() as u32;
        let circ = std::f32::consts::TAU * ra.max(rb);
        for i in 0..=segs {
            let ang = i as f32 / segs as f32 * std::f32::consts::TAU;
            let dir = t * ang.cos() + bt * ang.sin();
            let n = (dir + axis * slope).normalize();
            let u = i as f32 / segs as f32 * circ;
            self.v(a + dir * ra, n, Vec2::new(u, 0.0));
            self.v(b + dir * rb, n, Vec2::new(u, len));
        }
        for i in 0..segs as u32 {
            let v0 = base + i * 2;
            self.quad_idx(v0, v0 + 2, v0 + 3, v0 + 1);
        }
        for (on, c, r, n) in [(cap_a, a, ra, -axis), (cap_b, b, rb, axis)] {
            if !on || r <= 0.0 {
                continue;
            }
            let cb = self.mesh.verts.len() as u32;
            self.v(c, n, Vec2::new(r, r));
            for i in 0..=segs {
                let ang = i as f32 / segs as f32 * std::f32::consts::TAU;
                let dir = t * ang.cos() + bt * ang.sin();
                self.v(c + dir * r, n, Vec2::new(r + ang.cos() * r, r + ang.sin() * r));
            }
            for i in 0..segs as u32 {
                if n.dot(axis) > 0.0 {
                    self.tri(cb, cb + 1 + i, cb + 2 + i);
                } else {
                    self.tri(cb, cb + 2 + i, cb + 1 + i);
                }
            }
        }
    }
    /// Surface of revolution around local +Y. Profile is (radius, height) pairs going upward/outward;
    /// the outside is to the right of the profile direction. `sharp` duplicates profile vertices for hard creases.
    pub fn lathe(&mut self, profile: &[(f32, f32)], segs: usize, sharp: bool) {
        let segs = segs * self.detail;
        let n = profile.len();
        let mut plen = vec![0.0f32; n];
        for i in 1..n {
            let d = Vec2::new(profile[i].0 - profile[i - 1].0, profile[i].1 - profile[i - 1].1).length();
            plen[i] = plen[i - 1] + d;
        }
        let nrm2 = |i0: usize, i1: usize| -> Vec2 {
            let d = Vec2::new(profile[i1].0 - profile[i0].0, profile[i1].1 - profile[i0].1).normalize_or_zero();
            Vec2::new(d.y, -d.x) // (radial, axial)
        };
        let ring = |b: &mut Self, r: f32, y: f32, n2: Vec2, vcoord: f32| -> u32 {
            let base = b.mesh.verts.len() as u32;
            for i in 0..=segs {
                let ang = i as f32 / segs as f32 * std::f32::consts::TAU;
                let (s, c) = ang.sin_cos();
                b.v(Vec3::new(c * r, y, s * r), Vec3::new(c * n2.x, n2.y, s * n2.x), Vec2::new(i as f32 / segs as f32 * std::f32::consts::TAU * r.max(0.05), vcoord));
            }
            base
        };
        let connect = |b: &mut Self, r0: u32, r1: u32| {
            for i in 0..segs as u32 {
                b.quad_idx(r0 + i, r1 + i, r1 + i + 1, r0 + i + 1);
            }
        };
        if sharp {
            for i in 0..n - 1 {
                let n2 = nrm2(i, i + 1);
                let a = ring(self, profile[i].0, profile[i].1, n2, plen[i]);
                let b = ring(self, profile[i + 1].0, profile[i + 1].1, n2, plen[i + 1]);
                connect(self, a, b);
            }
        } else {
            let mut prev = 0;
            for i in 0..n {
                let n2 = if i == 0 {
                    nrm2(0, 1)
                } else if i == n - 1 {
                    nrm2(n - 2, n - 1)
                } else {
                    (nrm2(i - 1, i) + nrm2(i, i + 1)).normalize_or_zero()
                };
                let r = ring(self, profile[i].0, profile[i].1, n2, plen[i]);
                if i > 0 {
                    connect(self, prev, r);
                }
                prev = r;
            }
        }
    }
    /// Tube swept along a polyline with per-point radius.
    /// A piece of the lettering sheet laid flat: `rect` = [u0, v0, u1, v1] in the decal layer, `c` its centre,
    /// `right` and `up` its half extents as vectors. It faces along right x up.
    pub fn decal(&mut self, rect: [f32; 4], c: Vec3, right: Vec3, up: Vec3, rough: f32) {
        let (sc, off) = (self.uv_scale, self.uv_off);
        self.uv_scale = 1.0;
        self.uv_off = Vec2::ZERO;
        self.mat(crate::texgen::L_DECALS, M_DEFAULT, [255; 4], rough);
        let n = right.cross(up).normalize_or_zero();
        self.card(c - right - up, c + right - up, c + right + up, c - right + up, n, Vec2::new(rect[0], rect[1]), Vec2::new(rect[2], rect[3]));
        self.uv_scale = sc;
        self.uv_off = off;
    }

    /// A lathe about the vertical axis through `o`.
    pub fn lathe_at(&mut self, o: Vec3, profile: &[(f32, f32)], segs: usize) {
        self.with(Mat4::from_translation(o), |b| b.lathe(profile, segs, false));
    }

    pub fn tube(&mut self, path: &[Vec3], radius: &dyn Fn(usize) -> f32, segs: usize, cap_end: bool) {
        let segs = segs * self.detail;
        let n = path.len();
        if n < 2 {
            return;
        }
        let mut tangent = (path[1] - path[0]).normalize_or_zero();
        let mut side = if tangent.y.abs() < 0.9 { Vec3::Y.cross(tangent).normalize() } else { Vec3::X.cross(tangent).normalize() };
        let base = self.mesh.verts.len() as u32;
        let mut dist = 0.0;
        for i in 0..n {
            let t = if i == 0 {
                path[1] - path[0]
            } else if i == n - 1 {
                path[n - 1] - path[n - 2]
            } else {
                path[i + 1] - path[i - 1]
            }
            .normalize_or_zero();
            // parallel transport
            side = (side - t * side.dot(t)).normalize_or_zero();
            if side.length_squared() < 0.5 {
                side = if t.y.abs() < 0.9 { Vec3::Y.cross(t).normalize() } else { Vec3::X.cross(t).normalize() };
            }
            tangent = t;
            let up = tangent.cross(side);
            if i > 0 {
                dist += (path[i] - path[i - 1]).length();
            }
            let r = radius(i);
            for k in 0..=segs {
                let ang = k as f32 / segs as f32 * std::f32::consts::TAU;
                let d = side * ang.cos() + up * ang.sin();
                self.v(path[i] + d * r, d, Vec2::new(k as f32 / segs as f32 * std::f32::consts::TAU * radius(0), dist));
            }
        }
        let w = segs as u32 + 1;
        for i in 0..(n as u32 - 1) {
            for k in 0..segs as u32 {
                let a = base + i * w + k;
                self.quad_idx(a, a + 1, a + w + 1, a + w);
            }
        }
        if cap_end {
            let c = self.v(path[n - 1], tangent, Vec2::ZERO);
            let last = base + (n as u32 - 1) * w;
            for k in 0..segs as u32 {
                self.tri(c, last + k, last + k + 1);
            }
        }
    }
    /// Ellipsoid with optional radial displacement function of the unit direction.
    /// A rounded lump built from six patches (a sphere-ified cube), so the texture lies evenly
    /// everywhere instead of pinching together at two poles. `disp` moves the surface in and out.
    pub fn blob(&mut self, c: Vec3, r: Vec3, n: usize, disp: impl Fn(Vec3) -> f32) {
        let faces = [(Vec3::Y, Vec3::Z, Vec3::X), (Vec3::Z, Vec3::Y, Vec3::NEG_X), (Vec3::Z, Vec3::X, Vec3::Y), (Vec3::X, Vec3::Z, Vec3::NEG_Y), (Vec3::X, Vec3::Y, Vec3::Z), (Vec3::Y, Vec3::X, Vec3::NEG_Z)];
        let scale = (r.x + r.y + r.z) / 3.0 * 1.6;
        for (a, b, nrm) in faces {
            self.grid(
                n,
                n,
                false,
                |u, v| {
                    // tangent warp spreads the vertices evenly over the sphere
                    let (s, t) = (((u * 2.0 - 1.0) * std::f32::consts::FRAC_PI_4).tan(), ((v * 2.0 - 1.0) * std::f32::consts::FRAC_PI_4).tan());
                    let d = (nrm + a * s + b * t).normalize();
                    c + d * r * (1.0 + disp(d))
                },
                |u, v| Vec2::new(u * scale, v * scale),
            );
        }
    }

    pub fn ellipsoid(&mut self, c: Vec3, r: Vec3, nu: usize, nv: usize, disp: impl Fn(Vec3) -> f32) {
        let (nu, nv) = (nu * self.detail, nv * self.detail);
        self.grid(
            nu,
            nv,
            true,
            |u, v| {
                let th = u * std::f32::consts::TAU;
                let ph = (v * 0.998 + 0.001) * std::f32::consts::PI;
                let d = Vec3::new(ph.sin() * th.cos(), ph.cos(), ph.sin() * th.sin());
                c + d * r * (1.0 + disp(d))
            },
            |u, v| Vec2::new(u * 4.0 * r.x, v * 2.0 * r.y),
        );
    }
    /// A smooth skin over elliptical cross-sections strung along a spine: (centre, half-extent along
    /// `side`, half-extent across it). The sections are joined by a smooth curve, so a body, a limb or
    /// a boot comes out rounded however few sections describe it. Close an end with a tiny last section.
    pub fn loft(&mut self, secs: &[(Vec3, f32, f32)], side: Vec3, nu: usize, nv: usize) {
        let n = secs.len();
        let at = |v: f32| -> (Vec3, f32, f32) {
            let x = v.clamp(0.0, 1.0) * (n - 1) as f32;
            let i = (x as usize).min(n - 2);
            let f = x - i as f32;
            let g = |k: isize| secs[(i as isize + k).clamp(0, n as isize - 1) as usize];
            let (p0, p1, p2, p3) = (g(-1), g(0), g(1), g(2));
            let cr = |a: f32, b: f32, c: f32, d: f32| 0.5 * ((2.0 * b) + (-a + c) * f + (2.0 * a - 5.0 * b + 4.0 * c - d) * f * f + (-a + 3.0 * b - 3.0 * c + d) * f * f * f);
            (Vec3::new(cr(p0.0.x, p1.0.x, p2.0.x, p3.0.x), cr(p0.0.y, p1.0.y, p2.0.y, p3.0.y), cr(p0.0.z, p1.0.z, p2.0.z, p3.0.z)), cr(p0.1, p1.1, p2.1, p3.1).max(1e-4), cr(p0.2, p1.2, p2.2, p3.2).max(1e-4))
        };
        let len: f32 = secs.windows(2).map(|w| (w[1].0 - w[0].0).length()).sum();
        let girth = secs.iter().map(|s| s.1.max(s.2)).fold(0.0f32, f32::max) * std::f32::consts::TAU;
        self.grid(
            nu,
            nv,
            true,
            |u, v| {
                let (c, a, b) = at(v);
                let t = (at(v + 0.01).0 - at(v - 0.01).0).normalize_or(Vec3::Y);
                let s = (side - t * side.dot(t)).normalize_or(Vec3::Z);
                let up = s.cross(t);
                let th = u * std::f32::consts::TAU;
                c + s * (a * th.cos()) + up * (b * th.sin())
            },
            |u, v| Vec2::new(u * girth, v * len),
        );
    }
    /// Extrude a convex-ish 2D outline (in local XY) along Z from -depth/2 to +depth/2, with side walls.
    pub fn extrude(&mut self, outline: &[Vec2], depth: f32) {
        let n = outline.len();
        let hz = depth * 0.5;
        let c2 = outline.iter().fold(Vec2::ZERO, |a, b| a + *b) / n as f32;
        for (z, nz) in [(hz, 1.0f32), (-hz, -1.0)] {
            let base = self.mesh.verts.len() as u32;
            self.v(Vec3::new(c2.x, c2.y, z), Vec3::Z * nz, c2);
            for p in outline {
                self.v(Vec3::new(p.x, p.y, z), Vec3::Z * nz, *p);
            }
            for i in 0..n as u32 {
                let (a, b) = (base + 1 + i, base + 1 + (i + 1) % n as u32);
                if nz > 0.0 {
                    self.tri(base, a, b);
                } else {
                    self.tri(base, b, a);
                }
            }
        }
        for i in 0..n {
            let a = outline[i];
            let b = outline[(i + 1) % n];
            self.quad(Vec3::new(a.x, a.y, -hz), Vec3::new(b.x, b.y, -hz), Vec3::new(b.x, b.y, hz), Vec3::new(a.x, a.y, hz));
        }
    }
    pub fn append(&mut self, other: &Mesh, m: Mat4) {
        let base = self.mesh.verts.len() as u32;
        let nm = Mat3::from_mat4(m).inverse().transpose();
        for v in &other.verts {
            let mut nv = *v;
            nv.pos = m.transform_point3(Vec3::from(v.pos)).into();
            nv.nrm = (nm * Vec3::from(v.nrm)).normalize_or_zero().into();
            self.mesh.verts.push(nv);
        }
        self.mesh.idx.extend(other.idx.iter().map(|i| i + base));
    }
}

pub fn translate(x: f32, y: f32, z: f32) -> Mat4 {
    Mat4::from_translation(Vec3::new(x, y, z))
}

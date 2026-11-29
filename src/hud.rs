//! HUD: a tiny 2D batcher with a built-in stroke font rendered to a distance-field atlas.
use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct HudVert {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

pub const ATLAS_W: usize = 768;
pub const ATLAS_H: usize = 448;
const CELL_W: usize = 48;
const CELL_H: usize = 64;
const COLS: usize = 16;
const UNIT: f32 = 6.4;
const ORG_X: f32 = 11.0;
const ORG_Y: f32 = 13.0; // from the cell bottom

/// Glyph strokes on a 4x6 grid (y up). Polylines separated by '|'.
const GLYPHS: &[(char, &str, f32)] = &[
    ('A', "0,0 2,6 4,0|0.8,2.2 3.2,2.2", 5.4),
    ('B', "0,0 0,6 2.6,6 3.6,5.2 3.6,3.8 2.6,3 0,3|2.6,3 3.8,2.2 3.8,0.9 2.8,0 0,0", 5.3),
    ('C', "4,5 3,6 1,6 0,5 0,1 1,0 3,0 4,1", 5.4),
    ('D', "0,0 0,6 2.4,6 4,4.6 4,1.4 2.4,0 0,0", 5.4),
    ('E', "4,6 0,6 0,0 4,0|0,3 3,3", 5.2),
    ('F', "4,6 0,6 0,0|0,3 3,3", 5.0),
    ('G', "4,5 3,6 1,6 0,5 0,1 1,0 3,0 4,1 4,2.8 2.2,2.8", 5.4),
    ('H', "0,0 0,6|4,0 4,6|0,3 4,3", 5.4),
    ('I', "1,0 1,6", 2.6),
    ('J', "3.4,6 3.4,1.2 2.5,0 1.1,0 0.2,1.2", 4.8),
    ('K', "0,0 0,6|4,6 0,2.6|1.4,3.6 4,0", 5.2),
    ('L', "0,6 0,0 4,0", 5.0),
    ('M', "0,0 0,6 2.2,2.6 4.4,6 4.4,0", 5.8),
    ('N', "0,0 0,6 4,0 4,6", 5.4),
    ('O', "1,0 0,1 0,5 1,6 3,6 4,5 4,1 3,0 1,0", 5.4),
    ('P', "0,0 0,6 3,6 4,5 4,3.8 3,2.8 0,2.8", 5.2),
    ('Q', "1,0 0,1 0,5 1,6 3,6 4,5 4,1 3,0 1,0|2.4,1.6 4.2,-0.4", 5.4),
    ('R', "0,0 0,6 3,6 4,5 4,3.8 3,2.8 0,2.8|2,2.8 4,0", 5.3),
    ('S', "4,5 3,6 1,6 0,5 0,4 1,3.1 3,2.9 4,2 4,1 3,0 1,0 0,1", 5.4),
    ('T', "0,6 4,6|2,6 2,0", 5.0),
    ('U', "0,6 0,1 1,0 3,0 4,1 4,6", 5.4),
    ('V', "0,6 2,0 4,6", 5.2),
    ('W', "0,6 1.1,0 2.3,3.6 3.5,0 4.6,6", 6.0),
    ('X', "0,0 4,6|0,6 4,0", 5.2),
    ('Y', "0,6 2,3 4,6|2,3 2,0", 5.0),
    ('Z', "0,6 4,6 0,0 4,0", 5.2),
    ('0', "1,0 0,1 0,5 1,6 3,6 4,5 4,1 3,0 1,0", 5.4),
    ('1', "0.8,4.6 2.2,6 2.2,0|0.8,0 3.6,0", 5.4),
    ('2', "0,5 1,6 3,6 4,5 4,3.8 0,0 4,0", 5.4),
    ('3', "0,5 1,6 3,6 4,5 4,4 3,3.1 1.6,3.1|3,3.1 4,2.2 4,1 3,0 1,0 0,1", 5.4),
    ('4', "3.2,0 3.2,6 0,1.8 4,1.8", 5.4),
    ('5', "4,6 0.4,6 0,3.4 2.8,3.6 4,2.6 4,1 3,0 1,0 0,1", 5.4),
    ('6', "3.8,5.4 3,6 1.2,6 0,4.8 0,1 1,0 3,0 4,1 4,2.4 3,3.3 1,3.3 0,2.4", 5.4),
    ('7', "0,6 4,6 1.6,0", 5.4),
    ('8', "1,3.1 0,4 0,5 1,6 3,6 4,5 4,4 3,3.1 1,3.1 0,2.1 0,1 1,0 3,0 4,1 4,2.1 3,3.1", 5.4),
    ('9', "0.2,0.6 1,0 2.8,0 4,1.2 4,5 3,6 1,6 0,5 0,3.6 1,2.7 3,2.7 4,3.6", 5.4),
    ('.', "1,0 1,0.15", 2.4),
    (',', "1.2,0.3 0.6,-0.9", 2.4),
    (':', "1,1 1,1.15|1,4 1,4.15", 2.4),
    ('-', "0.4,3 3.2,3", 4.2),
    ('+', "0.4,3 3.6,3|2,1.4 2,4.6", 4.8),
    ('/', "0.2,-0.4 3.4,6.4", 4.2),
    ('%', "0.2,0 3.8,6|0.3,4.8 0.9,5.8 1.5,4.8 0.9,3.9 0.3,4.8|2.5,1.2 3.1,2.1 3.7,1.2 3.1,0.2 2.5,1.2", 5.4),
    ('(', "2.2,6.6 0.8,4.6 0.8,1.4 2.2,-0.6", 3.2),
    (')', "0.4,6.6 1.8,4.6 1.8,1.4 0.4,-0.6", 3.2),
    ('!', "1,6 1,1.9|1,0 1,0.15", 2.4),
    ('?', "0.2,5 1.2,6 2.8,6 3.8,5 3.8,4 2,2.8 2,1.9|2,0 2,0.15", 5.0),
    ('\'', "1,6 1,4.6", 2.2),
    ('>', "0.4,5 3.4,3 0.4,1", 4.6),
    ('<', "3.4,5 0.4,3 3.4,1", 4.6),
    ('=', "0.4,4 3.6,4|0.4,2 3.6,2", 4.8),
    ('[', "2.2,6.5 0.6,6.5 0.6,-0.5 2.2,-0.5", 3.2),
    (']', "0.4,6.5 2,6.5 2,-0.5 0.4,-0.5", 3.2),
    ('_', "0,-0.6 4,-0.6", 4.8),
    ('*', "2,1.4 2,4.6|0.6,2.2 3.4,3.8|0.6,3.8 3.4,2.2", 4.8),
    ('^', "0.4,2 2,4.4 3.6,2", 4.8),
    // a few Cyrillic letters for the title
    ('Й', "0,6 0,0 4,6 4,0|1.1,7.3 2,6.8 2.9,7.3", 5.4),
    ('Г', "4,6 0,6 0,0", 4.8),
    ('И', "0,6 0,0 4,6 4,0", 5.4),
    ('Я', "4,0 4,6 1,6 0,5 0,3.8 1,2.8 4,2.8|2,2.8 0,0", 5.3),
];

fn parse(s: &str) -> Vec<Vec<(f32, f32)>> {
    s.split('|').map(|pl| pl.split(' ').filter_map(|p| p.split_once(',').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))).collect()).collect()
}

fn glyph_index(c: char) -> Option<usize> {
    let c = match c {
        'А' => 'A',
        'Т' => 'T',
        'а'..='я' => c.to_uppercase().next().unwrap(),
        _ => c.to_ascii_uppercase(),
    };
    GLYPHS.iter().position(|g| g.0 == c)
}

/// A line of text as a distance field, for lettering baked into textures. Returns the text's width and a
/// function giving the distance from a point to the nearest stroke. Units are the font's own: a capital is
/// 6 high, the baseline is y = 0, x runs from 0 at the left of the first letter.
pub fn text_field(text: &str) -> (f32, impl Fn(f32, f32) -> f32) {
    let mut glyphs: Vec<(f32, f32, Vec<[f32; 4]>)> = Vec::new();
    let mut x = 0.0f32;
    for ch in text.chars() {
        let Some(gi) = glyph_index(ch) else {
            x += 3.0;
            continue;
        };
        let (_, def, adv) = GLYPHS[gi];
        let mut segs = Vec::new();
        for pl in parse(def) {
            for w in pl.windows(2) {
                segs.push([w[0].0 + x, w[0].1, w[1].0 + x, w[1].1]);
            }
        }
        glyphs.push((x, x + adv, segs));
        x += adv;
    }
    let width = x;
    (width, move |px: f32, py: f32| {
        let mut d = 1e9f32;
        for (x0, x1, segs) in &glyphs {
            if px < *x0 - 1.5 || px > *x1 + 1.5 {
                continue;
            }
            for s in segs {
                let (dx, dy) = (s[2] - s[0], s[3] - s[1]);
                let t = (((px - s[0]) * dx + (py - s[1]) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
                d = d.min(((px - s[0] - dx * t).powi(2) + (py - s[1] - dy * t).powi(2)).sqrt());
            }
        }
        d
    })
}

/// Distance-field atlas for the stroke font (R8).
pub fn font_atlas() -> Vec<u8> {
    let mut out = vec![0u8; ATLAS_W * ATLAS_H];
    for (gi, (_, def, _)) in GLYPHS.iter().enumerate() {
        let strokes = parse(def);
        let (cx, cy) = (gi % COLS * CELL_W, gi / COLS * CELL_H);
        for y in 0..CELL_H {
            for x in 0..CELL_W {
                // glyph space (units), y up
                let gx = (x as f32 + 0.5 - ORG_X) / UNIT;
                let gy = ((CELL_H - 1 - y) as f32 + 0.5 - ORG_Y) / UNIT;
                let mut d = 1e9f32;
                for pl in &strokes {
                    for w in pl.windows(2) {
                        let (ax, ay, bx, by) = (w[0].0, w[0].1, w[1].0, w[1].1);
                        let (dx, dy) = (bx - ax, by - ay);
                        let t = (((gx - ax) * dx + (gy - ay) * dy) / (dx * dx + dy * dy).max(1e-6)).clamp(0.0, 1.0);
                        let dd = ((gx - ax - dx * t).powi(2) + (gy - ay - dy * t).powi(2)).sqrt();
                        d = d.min(dd);
                    }
                }
                let sd = (d - 0.36) * UNIT; // px, negative inside
                let v = (0.5 - sd / 12.0).clamp(0.0, 1.0);
                out[(cy + y) * ATLAS_W + cx + x] = (v * 255.0) as u8;
            }
        }
    }
    out
}

pub type Color = [u8; 4];
pub const WHITE: Color = [240, 238, 230, 255];
pub const DIM: Color = [240, 238, 230, 110];
pub const AMBER: Color = [255, 176, 46, 255];
pub const GREEN: Color = [120, 220, 110, 255];
pub const RED: Color = [240, 70, 50, 255];
pub const SHADOW: Color = [0, 0, 0, 150];

#[derive(Default)]
pub struct Hud {
    pub verts: Vec<HudVert>,
    pub idx: Vec<u32>,
    pub w: f32,
    pub h: f32,
    /// UI scale (1 at 1080p)
    pub s: f32,
}

impl Hud {
    pub fn begin(&mut self, w: u32, h: u32) {
        self.verts.clear();
        self.idx.clear();
        self.w = w as f32;
        self.h = h as f32;
        self.s = (h as f32 / 1080.0).max(0.6);
    }
    fn v(&mut self, x: f32, y: f32, u: f32, vv: f32, c: Color) -> u32 {
        self.verts.push(HudVert { pos: [x / self.w * 2.0 - 1.0, 1.0 - y / self.h * 2.0], uv: [u, vv], color: c });
        self.verts.len() as u32 - 1
    }
    pub fn quad(&mut self, p: [(f32, f32); 4], c: Color) {
        let a = self.v(p[0].0, p[0].1, -1.0, 0.0, c);
        let b = self.v(p[1].0, p[1].1, -1.0, 0.0, c);
        let cc = self.v(p[2].0, p[2].1, -1.0, 0.0, c);
        let d = self.v(p[3].0, p[3].1, -1.0, 0.0, c);
        self.idx.extend_from_slice(&[a, b, cc, a, cc, d]);
    }
    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        self.quad([(x, y), (x + w, y), (x + w, y + h), (x, y + h)], c);
    }
    /// Rectangle with chamfered corners.
    pub fn panel(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, c: Color) {
        self.rect(x + r, y, w - 2.0 * r, h, c);
        self.quad([(x, y + r), (x + r, y), (x + r, y + h), (x, y + h - r)], c);
        self.quad([(x + w - r, y), (x + w, y + r), (x + w, y + h - r), (x + w - r, y + h)], c);
    }
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, c: Color) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let l = (dx * dx + dy * dy).sqrt().max(1e-4);
        let (nx, ny) = (-dy / l * width * 0.5, dx / l * width * 0.5);
        self.quad([(x0 + nx, y0 + ny), (x1 + nx, y1 + ny), (x1 - nx, y1 - ny), (x0 - nx, y0 - ny)], c);
    }
    /// Arc from angle a0 to a1 (radians, clockwise from +x on screen).
    pub fn arc(&mut self, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, width: f32, c: Color) {
        let n = (((a1 - a0).abs() * r / 5.0).ceil() as usize).clamp(2, 96);
        let (r0, r1) = (r - width * 0.5, r + width * 0.5);
        let mut prev: Option<(u32, u32)> = None;
        for i in 0..=n {
            let a = a0 + (a1 - a0) * i as f32 / n as f32;
            let (s, co) = a.sin_cos();
            let i0 = self.v(cx + co * r0, cy + s * r0, -1.0, 0.0, c);
            let i1 = self.v(cx + co * r1, cy + s * r1, -1.0, 0.0, c);
            if let Some((p0, p1)) = prev {
                self.idx.extend_from_slice(&[p0, p1, i1, p0, i1, i0]);
            }
            prev = Some((i0, i1));
        }
    }
    pub fn text_width(&self, size: f32, s: &str) -> f32 {
        let k = size / 6.0;
        s.chars().map(|c| if c == ' ' { 3.0 } else { glyph_index(c).map_or(4.0, |g| GLYPHS[g].2) } * k).sum()
    }
    /// Draw text; (x, y) is the top-left of the cap height, `size` the cap height in pixels.
    pub fn text(&mut self, x: f32, y: f32, size: f32, c: Color, s: &str) -> f32 {
        let k = size / 6.0; // px per glyph unit
        let px = k / UNIT; // screen px per atlas px
        let mut cx = x;
        for ch in s.chars() {
            if ch == ' ' {
                cx += 3.0 * k;
                continue;
            }
            let Some(g) = glyph_index(ch) else {
                cx += 4.0 * k;
                continue;
            };
            let (ax, ay) = ((g % COLS * CELL_W) as f32, (g / COLS * CELL_H) as f32);
            // cell rect on screen: baseline at y + size
            let x0 = cx - ORG_X * px;
            let y1 = y + size + ORG_Y * px;
            let y0 = y1 - CELL_H as f32 * px;
            let x1 = x0 + CELL_W as f32 * px;
            let (u0, v0, u1, v1) = (ax / ATLAS_W as f32, ay / ATLAS_H as f32, (ax + CELL_W as f32) / ATLAS_W as f32, (ay + CELL_H as f32) / ATLAS_H as f32);
            let a = self.v(x0, y0, u0, v0, c);
            let b = self.v(x1, y0, u1, v0, c);
            let cc = self.v(x1, y1, u1, v1, c);
            let d = self.v(x0, y1, u0, v1, c);
            self.idx.extend_from_slice(&[a, b, cc, a, cc, d]);
            cx += GLYPHS[g].2 * k;
        }
        cx - x
    }
    pub fn text_shadow(&mut self, x: f32, y: f32, size: f32, c: Color, s: &str) -> f32 {
        let o = (size * 0.07).max(1.0);
        self.text(x + o, y + o, size, [0, 0, 0, (c[3] as f32 * 0.6) as u8], s);
        self.text(x, y, size, c, s)
    }
    pub fn text_center(&mut self, cx: f32, y: f32, size: f32, c: Color, s: &str) {
        let w = self.text_width(size, s);
        self.text_shadow(cx - w * 0.5, y, size, c, s);
    }
    pub fn text_right(&mut self, x_right: f32, y: f32, size: f32, c: Color, s: &str) {
        let w = self.text_width(size, s);
        self.text_shadow(x_right - w, y, size, c, s);
    }
}

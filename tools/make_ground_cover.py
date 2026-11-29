#!/usr/bin/env python3
"""Draw the two extra sheets of ground plants (fol_ground_a.png, fol_ground_b.png).

Each sheet is 4 x 4 tiles, one plant per tile, growing up from the bottom centre of its tile.
Sheet A: meadow and verge (grasses, plantain, dandelion, clovers, yarrow, thistle, dock, burdock ...).
Sheet B: water's edge, wood and waste ground (reeds, cattail, rushes, horsetail, saplings ...).
Nothing but PIL is needed; the saplings borrow the photographed sprays of fol_birch / fol_bush.

usage: make_ground_cover.py <assets/textures dir>
"""
import math
import random
import sys

from PIL import Image, ImageDraw, ImageFilter, ImageChops

OUT = sys.argv[1]
S = 512  # a tile is drawn at twice its final size
BASE = S - 3


def shade(c, k):
    return tuple(max(0, min(255, int(v * k))) for v in c)


def mixc(a, b, t):
    return tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3))


def jit(rng, c, v=0.1, hue=0.06):
    k = rng.uniform(1 - v, 1 + v)
    h = rng.uniform(-hue, hue)
    return shade((c[0] * (1 + h), c[1], c[2] * (1 - h)), k)


def spine(x, y, ang, ln, curve=0.0, n=12):
    """Points of a centre line starting at (x, y), heading `ang` degrees clockwise from up, bending by `curve`."""
    pts = [(x, y)]
    for i in range(n):
        a = math.radians(ang + curve * ((i + 0.5) / n) ** 1.5)
        x += math.sin(a) * ln / n
        y -= math.cos(a) * ln / n
        pts.append((x, y))
    return pts


def ribbon(d, pts, prof, col, col2=None):
    """A shape of half-width prof(t) about a centre line; col2 paints the far half (a fold)."""
    n = len(pts) - 1
    left, right = [], []
    for i, (x, y) in enumerate(pts):
        j0, j1 = max(i - 1, 0), min(i + 1, n)
        dx, dy = pts[j1][0] - pts[j0][0], pts[j1][1] - pts[j0][1]
        l = math.hypot(dx, dy) or 1.0
        w = prof(i / n)
        left.append((x - dy / l * w, y + dx / l * w))
        right.append((x + dy / l * w, y - dx / l * w))
    d.polygon(left + right[::-1], fill=col + (255,))
    if col2:
        d.polygon(left + pts[::-1], fill=col2 + (255,))


def blade(d, rng, x, ang, ln, w, col, curve=None):
    if curve is None:
        curve = rng.gauss(0, 30)
    pts = spine(x, BASE, ang, ln, curve)
    ribbon(d, pts, lambda t: max(0.9, w * (1 - t) ** 0.6), col, shade(col, 0.82))
    return pts[-1]


PROFILES = {
    "ovate": lambda t: math.sin(math.pi * t ** 0.62),
    "lance": lambda t: math.sin(math.pi * t ** 0.85),
    "heart": lambda t: math.sin(math.pi * t ** 0.36) * (1.0 - 0.2 * t),
    "round": lambda t: math.sin(math.pi * t) ** 0.6,
    "tooth": lambda t: math.sin(math.pi * t ** 0.8) * (0.5 + 0.5 * abs(math.sin(t * 7.5 * math.pi))),
    "spiny": lambda t: math.sin(math.pi * t ** 0.8) * (0.35 + 0.65 * abs(math.sin(t * 6.5 * math.pi)) ** 2),
    "feather": lambda t: math.sin(math.pi * t ** 0.7) * (0.25 + 0.75 * abs(math.sin(t * 11.5 * math.pi))),
    "strap": lambda t: min(1.0, 6 * t + 0.4) * (1 - t) ** 0.35,
}


def leaf(d, rng, x, y, ang, ln, wid, col, kind="ovate", curve=None, veins=4):
    if curve is None:
        curve = rng.gauss(0, 22)
    pts = spine(x, y, ang, ln, curve, 16)
    pf = PROFILES[kind]
    ribbon(d, pts, lambda t: wid * pf(max(t, 1e-3)), col, shade(col, 0.8))
    rib = shade(col, 1.28)
    d.line(pts, fill=rib + (255,), width=max(1, int(wid * 0.07)))
    n = len(pts) - 1
    for k in range(veins):
        i = int(n * (0.18 + 0.6 * k / max(veins, 1)))
        px, py = pts[i]
        dx, dy = pts[i + 1][0] - px, pts[i + 1][1] - py
        l = math.hypot(dx, dy) or 1.0
        w = wid * pf(i / n) * 0.8
        for sgn in (-1, 1):
            ex = px + dx / l * w * 0.6 - sgn * dy / l * w
            ey = py + dy / l * w * 0.6 + sgn * dx / l * w
            d.line([(px, py), (ex, ey)], fill=shade(col, 1.15) + (255,), width=1)
    return pts[-1]


def stem(d, rng, x, ang, ln, w, col, curve=None, y=None):
    pts = spine(x, BASE if y is None else y, ang, ln, rng.gauss(0, 14) if curve is None else curve)
    d.line(pts, fill=col + (255,), width=max(2, int(w)), joint="curve")
    return pts


def dots(d, rng, x, y, sx, sy, n, r, cols):
    for _ in range(n):
        bx, by = x + rng.gauss(0, sx), y + rng.gauss(0, sy)
        rr = r * rng.uniform(0.7, 1.25)
        d.ellipse((bx - rr, by - rr, bx + rr, by + rr), fill=rng.choice(cols) + (255,))


def daisy(d, rng, x, y, r, petal, eye, n=12):
    for k in range(n):
        a = math.radians(k * 360 / n + rng.uniform(-8, 8))
        px, py = x + math.cos(a) * r * 0.62, y + math.sin(a) * r * 0.46
        d.ellipse((px - r * 0.4, py - r * 0.3, px + r * 0.4, py + r * 0.3), fill=jit(rng, petal, 0.05, 0.0) + (255,))
    d.ellipse((x - r * 0.33, y - r * 0.27, x + r * 0.33, y + r * 0.27), fill=eye + (255,))


GREEN = (86, 132, 52)
DARK = (58, 100, 44)
BLUEG = (84, 124, 84)
YELG = (128, 150, 58)
GREY = (124, 140, 108)
STRAW = (176, 150, 92)
BROWN = (104, 70, 40)
WHITE = (214, 212, 200)


def tuft(d, rng, n, ln, w, col, spread=34, xs=60, straw=0.0):
    """A clump of blades: the back ones darker, the front ones brighter. Returns the blade tips."""
    tips = []
    for i in range(n):
        k = 0.62 + 0.5 * i / n
        c = jit(rng, mixc(col, STRAW, 1.0) if rng.random() < straw else col, 0.1)
        a = rng.gauss(0, spread)
        x = S / 2 + rng.gauss(0, xs) + a * 0.7
        tips.append(blade(d, rng, x, a, rng.uniform(ln[0], ln[1]) * (0.75 + 0.25 * k), rng.uniform(w[0], w[1]), shade(c, k)))
    return tips


# ---------------------------------------------------------------------------------- sheet A
def a_fescue(d, rng):
    tuft(d, rng, 150, (150, 330), (1.6, 2.6), BLUEG, 30, 55, 0.12)


def a_timothy(d, rng):
    tuft(d, rng, 46, (160, 300), (3, 5.5), GREEN, 24, 60)
    for i in range(9):
        p = stem(d, rng, S / 2 + rng.gauss(0, 80), rng.gauss(0, 9), rng.uniform(330, 470), 3, jit(rng, YELG))
        a, b = p[-4], p[-1]
        d.line([a, b], fill=jit(rng, (150, 160, 96)) + (255,), width=11)


def a_cocksfoot(d, rng):
    tuft(d, rng, 60, (190, 340), (4, 7), (96, 140, 62), 28, 60, 0.08)
    for i in range(7):
        p = stem(d, rng, S / 2 + rng.gauss(0, 70), rng.gauss(0, 12), rng.uniform(340, 480), 3, jit(rng, YELG))
        for k in range(5):
            q = p[-1 - k * 2]
            dots(d, rng, q[0] + rng.choice([-1, 1]) * (4 + k * 4), q[1], 6, 5, 9, 4.5, [(150, 150, 104), (168, 160, 110), (130, 138, 92)])


def a_sedge(d, rng):
    for i in range(70):
        k = 0.62 + 0.5 * i / 70
        a = rng.gauss(0, 30)
        blade(d, rng, S / 2 + rng.gauss(0, 40) + a, a, rng.uniform(200, 400), rng.uniform(4, 7), shade(jit(rng, YELG), k), curve=a * 2.2 + rng.gauss(0, 20))
    for i in range(6):
        p = stem(d, rng, S / 2 + rng.gauss(0, 60), rng.gauss(0, 14), rng.uniform(260, 380), 3, jit(rng, YELG))
        d.line([p[-3], p[-1]], fill=(74, 56, 34, 255), width=9)


def a_plantain(d, rng):
    for i in range(13):
        a = -84 + 168 * i / 12 + rng.uniform(-8, 8)
        k = 0.7 + 0.35 * (1 - abs(a) / 90) * rng.uniform(0.9, 1.1)
        leaf(d, rng, S / 2 + a * 0.5, BASE, a, rng.uniform(150, 220), rng.uniform(36, 50), shade(jit(rng, DARK), k + 0.2), "ovate", curve=a * 0.5, veins=0)
    for i in range(6):
        p = stem(d, rng, S / 2 + rng.gauss(0, 40), rng.gauss(0, 14), rng.uniform(250, 400), 3, (104, 128, 70))
        d.line([p[-5], p[-1]], fill=jit(rng, (130, 118, 84)) + (255,), width=10)


def a_dandelion(d, rng):
    for i in range(15):
        a = -86 + 172 * i / 14 + rng.uniform(-8, 8)
        leaf(d, rng, S / 2 + a * 0.4, BASE, a, rng.uniform(150, 250), rng.uniform(30, 42), shade(jit(rng, GREEN), 0.8 + 0.3 * rng.random()), "tooth", curve=a * 0.6, veins=0)
    for i in range(6):
        p = stem(d, rng, S / 2 + rng.gauss(0, 60), rng.gauss(0, 12), rng.uniform(200, 400), 4, (150, 156, 104))
        x, y = p[-1]
        if i % 3 == 2:
            # a clock: a pale ball of down
            dots(d, rng, x, y, 9, 9, 60, 3, [(210, 210, 204), (190, 192, 186), (226, 226, 220)])
        else:
            dots(d, rng, x, y, 9, 5, 46, 4, [(240, 200, 24), (232, 180, 16), (248, 214, 40)])


def clover(d, rng, heads, hl, cols):
    for i in range(70):
        x, y = S / 2 + rng.gauss(0, 95), BASE - abs(rng.gauss(0, 1)) * hl * 0.55 - 14
        c = shade(jit(rng, GREEN), 0.72 + 0.4 * i / 70)
        d.line([(x, y), (x + rng.gauss(0, 10), BASE)], fill=shade(c, 0.8) + (255,), width=2)
        for k in range(3):
            a = math.radians(k * 120 + rng.uniform(0, 60))
            px, py = x + math.cos(a) * 11, y + math.sin(a) * 9
            d.ellipse((px - 11, py - 9, px + 11, py + 9), fill=c + (255,))
            d.arc((px - 7, py - 6, px + 7, py + 6), 200, 340, fill=shade(c, 1.4) + (255,), width=2)
    for i in range(heads):
        p = stem(d, rng, S / 2 + rng.gauss(0, 85), rng.gauss(0, 12), rng.uniform(hl * 0.6, hl), 3, (96, 126, 62))
        dots(d, rng, p[-1][0], p[-1][1], 9, 8, 40, 3.6, cols)


def a_white_clover(d, rng):
    clover(d, rng, 9, 210, [(222, 220, 206), (204, 200, 186), (228, 210, 204)])


def a_red_clover(d, rng):
    clover(d, rng, 8, 380, [(196, 96, 150), (214, 130, 176), (170, 72, 128)])


def a_yarrow(d, rng):
    for i in range(16):
        a = rng.gauss(0, 40)
        leaf(d, rng, S / 2 + rng.gauss(0, 60), BASE, a, rng.uniform(120, 230), rng.uniform(16, 24), shade(jit(rng, GREY), 0.75 + 0.3 * rng.random()), "feather", veins=0)
    for i in range(7):
        p = stem(d, rng, 90 + i * 55 + rng.uniform(-18, 18), rng.gauss(0, 8), rng.uniform(300, 450), 4, (112, 128, 84))
        for k in range(3):
            q = p[3 + k * 3]
            leaf(d, rng, q[0], q[1], rng.choice([-60, 60]) + rng.gauss(0, 12), 60, 10, jit(rng, GREY), "feather", veins=0)
        x, y = p[-1]
        for k in range(7):
            ex, ey = x + (k - 3) * 9 + rng.gauss(0, 2), y - 14 + abs(k - 3) * 3
            d.line([p[-2], (ex, ey)], fill=(120, 136, 90, 255), width=2)
            dots(d, rng, ex, ey, 6, 3.5, 12, 3.4, [WHITE, (198, 196, 184), (226, 224, 214)])


def a_thistle(d, rng):
    for i in range(4):
        p = stem(d, rng, 120 + i * 90 + rng.uniform(-25, 25), rng.gauss(0, 7), rng.uniform(300, 460), 7, (100, 124, 86))
        for k in range(7):
            q = p[1 + k * 3 // 2]
            sgn = 1 if k % 2 else -1
            leaf(d, rng, q[0], q[1], sgn * rng.uniform(48, 80), rng.uniform(70, 130) * (1 - k * 0.07), 20, shade(jit(rng, (92, 122, 84)), 0.8 + 0.3 * rng.random()), "spiny", veins=0)
        for q in ([p[-1]] if i % 2 else [p[-1], (p[-4][0] + 34, p[-4][1] - 20)]):
            d.line([p[-4], q], fill=(100, 124, 86, 255), width=4)
            x, y = q
            d.ellipse((x - 15, y - 6, x + 15, y + 26), fill=(84, 108, 74, 255))
            for k in range(26):
                a = math.radians(rng.uniform(-60, 60))
                l = rng.uniform(18, 30)
                d.line([(x + rng.gauss(0, 6), y), (x + math.sin(a) * l, y - math.cos(a) * l)], fill=jit(rng, (168, 84, 180), 0.12) + (255,), width=3)


def a_dock(d, rng):
    for i in range(9):
        a = -70 + 140 * i / 8 + rng.uniform(-10, 10)
        leaf(d, rng, S / 2 + a * 0.6, BASE, a, rng.uniform(190, 300), rng.uniform(34, 50), shade(jit(rng, DARK), 0.85 + 0.35 * rng.random()), "lance", curve=a * 0.7)
    for i in range(4):
        p = stem(d, rng, S / 2 + rng.gauss(0, 60), rng.gauss(0, 8), rng.uniform(380, 480), 5, (120, 88, 56))
        for k in range(5, len(p)):
            for sgn in (-1, 1):
                l = (len(p) - k) * 4 + 8
                ex, ey = p[k][0] + sgn * l, p[k][1] - l * 0.8
                d.line([p[k], (ex, ey)], fill=(126, 84, 50, 255), width=2)
                dots(d, rng, (p[k][0] + ex) / 2, (p[k][1] + ey) / 2, l * 0.3, l * 0.3, 14, 3.6, [(140, 72, 40), (120, 58, 34), (164, 98, 52)])


def a_burdock(d, rng):
    for i in range(9):
        a = -62 + 124 * i / 8 + rng.uniform(-10, 10)
        x = S / 2 + a * 0.4
        ln = rng.uniform(70, 150)
        p = stem(d, rng, x, a * 0.6, ln, 6, (108, 120, 80), curve=a * 0.4)
        leaf(d, rng, p[-1][0], p[-1][1], a * 0.9 + rng.gauss(0, 12), rng.uniform(130, 180), rng.uniform(58, 80), shade(jit(rng, (76, 116, 60)), 0.78 + 0.4 * i / 9 * rng.uniform(0.8, 1.2)), "heart", veins=6)
    for i in range(3):
        p = stem(d, rng, S / 2 + rng.gauss(0, 50), rng.gauss(0, 10), rng.uniform(380, 470), 6, (110, 104, 76))
        for k in range(5):
            q = p[-1 - k]
            x, y = q[0] + rng.choice([-1, 1]) * rng.uniform(4, 22), q[1]
            d.ellipse((x - 11, y - 11, x + 11, y + 11), fill=(96, 104, 66, 255))
            dots(d, rng, x, y - 9, 5, 2, 9, 3, [(150, 70, 150), (124, 54, 122)])


def a_tansy(d, rng):
    for i in range(6):
        p = stem(d, rng, 90 + i * 66 + rng.uniform(-18, 18), rng.gauss(0, 7), rng.uniform(330, 460), 5, (96, 116, 62))
        for k in range(8):
            q = p[1 + k]
            leaf(d, rng, q[0], q[1], (1 if k % 2 else -1) * rng.uniform(50, 78), rng.uniform(60, 100) * (1 - k * 0.05), 14, shade(jit(rng, DARK), 0.9 + 0.3 * rng.random()), "feather", veins=0)
        x, y = p[-1]
        for k in range(9):
            ex, ey = x + (k - 4) * 8 + rng.gauss(0, 2), y - 10 + abs(k - 4) * 2.5
            d.line([p[-2], (ex, ey)], fill=(110, 130, 70, 255), width=2)
            d.ellipse((ex - 6, ey - 5, ex + 6, ey + 5), fill=jit(rng, (236, 190, 22), 0.08, 0) + (255,))


def a_blue(d, rng):
    tuft(d, rng, 40, (120, 250), (2.5, 4), GREEN, 30, 80)
    for i in range(9):
        p = stem(d, rng, S / 2 + rng.gauss(0, 100), rng.gauss(0, 10), rng.uniform(250, 450), 3, (92, 118, 66))
        for k in range(2):
            q = p[4 + k * 3]
            leaf(d, rng, q[0], q[1], rng.choice([-50, 50]), 50, 7, jit(rng, GREEN), "lance", veins=0)
        if i % 3 == 0:
            # bellflowers hang down the stem
            for k in range(4):
                q = p[-1 - k * 2]
                x, y = q[0] + rng.choice([-9, 9]), q[1] + 6
                d.polygon([(x - 4, y - 9), (x + 4, y - 9), (x + 10, y + 9), (x - 10, y + 9)], fill=jit(rng, (122, 96, 196), 0.08) + (255,))
        else:
            daisy(d, rng, p[-1][0], p[-1][1], rng.uniform(15, 20), (86, 112, 214), (60, 50, 130), 10)


def a_chamomile(d, rng):
    for i in range(30):
        a = rng.gauss(0, 34)
        leaf(d, rng, S / 2 + rng.gauss(0, 80), BASE, a, rng.uniform(110, 260), 11, shade(jit(rng, (96, 140, 66)), 0.75 + 0.35 * rng.random()), "feather", veins=0)
    for i in range(16):
        p = stem(d, rng, S / 2 + rng.gauss(0, 105), rng.gauss(0, 12), rng.uniform(200, 440), 3, (104, 136, 72))
        daisy(d, rng, p[-1][0], p[-1][1], rng.uniform(13, 18), (222, 222, 212), (232, 184, 28))


def a_mugwort(d, rng):
    for i in range(7):
        p = stem(d, rng, 80 + i * 60 + rng.uniform(-20, 20), rng.gauss(0, 8), rng.uniform(360, 490), 5, (116, 100, 84))
        for k in range(11):
            q = p[1 + k]
            f = 1 - k / 13
            leaf(d, rng, q[0], q[1], (1 if k % 2 else -1) * rng.uniform(40, 66), rng.uniform(60, 110) * f, 16 * f + 4, shade(jit(rng, (104, 124, 96)), 0.8 + 0.4 * rng.random()), "feather", veins=0)
        for k in range(8):
            q = p[-1 - k // 2]
            dots(d, rng, q[0], q[1], 9, 12, 8, 3, [(150, 150, 118), (132, 128, 96), (170, 164, 124)])


# ---------------------------------------------------------------------------------- sheet B
def b_reed(d, rng):
    for i in range(11):
        k = 0.7 + 0.4 * i / 11
        p = stem(d, rng, 60 + i * 38 + rng.uniform(-14, 14), rng.gauss(0, 4), rng.uniform(380, 500), 5, shade(jit(rng, (140, 150, 84)), k), curve=rng.gauss(0, 8))
        for j in range(5):
            q = p[2 + j * 2]
            sgn = 1 if (i + j) % 2 else -1
            leaf(d, rng, q[0], q[1], sgn * rng.uniform(18, 40), rng.uniform(110, 190), rng.uniform(7, 11), shade(jit(rng, (108, 146, 70)), k), "strap", curve=sgn * rng.uniform(30, 80), veins=0)
        if i % 3 != 1:
            x, y = p[-1]
            for j in range(30):
                a = math.radians(rng.gauss(18, 26))
                l = rng.uniform(20, 62)
                sx, sy = x + rng.gauss(0, 3), y + rng.uniform(0, 44)
                d.line([(sx, sy), (sx + math.sin(a) * l * 0.5, sy - math.cos(a) * l * 0.5 + 16)], fill=jit(rng, (150, 118, 92), 0.12) + (255,), width=3)


def b_cattail(d, rng):
    for i in range(30):
        k = 0.66 + 0.45 * i / 30
        a = rng.gauss(0, 9)
        blade(d, rng, S / 2 + rng.gauss(0, 95), a, rng.uniform(330, 500), rng.uniform(5, 8), shade(jit(rng, (96, 136, 70)), k), curve=rng.gauss(0, 14))
    for i in range(5):
        p = stem(d, rng, 110 + i * 72 + rng.uniform(-22, 22), rng.gauss(0, 4), rng.uniform(360, 470), 4, (128, 136, 80), curve=rng.gauss(0, 5))
        d.line([p[-6], p[-2]], fill=jit(rng, (92, 58, 34), 0.08) + (255,), width=17)
        d.line([p[-6], p[-5]], fill=(120, 80, 48, 255), width=13)


def b_rush(d, rng):
    for i in range(120):
        k = 0.6 + 0.5 * i / 120
        a = rng.gauss(0, 15)
        tip = blade(d, rng, S / 2 + rng.gauss(0, 46) + a, a, rng.uniform(230, 440), rng.uniform(1.6, 2.4), shade(jit(rng, (72, 112, 62)), k), curve=rng.gauss(0, 8))
        if i % 5 == 0:
            dots(d, rng, tip[0] + 5, tip[1] + 34, 5, 6, 9, 3, [(110, 76, 44), (136, 96, 56)])


def b_horsetail(d, rng):
    for i in range(8):
        k = 0.75 + 0.35 * i / 8
        c = shade(jit(rng, (96, 148, 78)), k)
        p = stem(d, rng, 70 + i * 54 + rng.uniform(-16, 16), rng.gauss(0, 6), rng.uniform(250, 460), 4, c, curve=rng.gauss(0, 6))
        for j in range(2, len(p)):
            l = (len(p) - j) * 9 + 10
            for sgn in (-1, 1):
                for a in (38, 62, 84):
                    ang = math.radians(sgn * (a + rng.uniform(-6, 6)))
                    d.line([p[j], (p[j][0] + math.sin(ang) * l, p[j][1] - math.cos(ang) * l)], fill=c + (255,), width=2)


def b_marigold(d, rng):
    for i in range(16):
        a = rng.uniform(-70, 70)
        p = stem(d, rng, S / 2 + a * 0.8, a * 0.5, rng.uniform(60, 190), 5, (96, 130, 66), curve=a * 0.3)
        leaf(d, rng, p[-1][0], p[-1][1] + 20, a * 0.4, rng.uniform(70, 110), rng.uniform(44, 62), shade(jit(rng, (66, 118, 50)), 0.8 + 0.4 * i / 16), "round", veins=5)
    for i in range(7):
        p = stem(d, rng, S / 2 + rng.gauss(0, 85), rng.gauss(0, 12), rng.uniform(200, 320), 4, (104, 136, 66))
        x, y = p[-1]
        for k in range(5):
            a = math.radians(k * 72 + rng.uniform(-10, 10))
            px, py = x + math.cos(a) * 10, y + math.sin(a) * 8
            d.ellipse((px - 10, py - 8, px + 10, py + 8), fill=jit(rng, (242, 198, 20), 0.06, 0) + (255,))
        d.ellipse((x - 5, y - 4, x + 5, y + 4), fill=(206, 150, 16, 255))


def b_meadowsweet(d, rng):
    for i in range(5):
        p = stem(d, rng, 110 + i * 74 + rng.uniform(-22, 22), rng.gauss(0, 7), rng.uniform(330, 440), 5, (124, 92, 70))
        for k in range(6):
            q = p[1 + k * 3 // 2]
            leaf(d, rng, q[0], q[1], (1 if k % 2 else -1) * rng.uniform(46, 72), rng.uniform(80, 130) * (1 - 0.07 * k), 22, shade(jit(rng, DARK), 0.9 + 0.3 * rng.random()), "tooth")
        x, y = p[-1]
        dots(d, rng, x, y - 6, 26, 20, 150, 3.4, [(226, 220, 190), (208, 202, 170), (236, 232, 210)])


def b_loosestrife(d, rng):
    for i in range(6):
        p = stem(d, rng, 90 + i * 66 + rng.uniform(-20, 20), rng.gauss(0, 6), rng.uniform(350, 480), 5, (104, 116, 70))
        for k in range(6):
            q = p[1 + k]
            leaf(d, rng, q[0], q[1], (1 if k % 2 else -1) * rng.uniform(42, 64), rng.uniform(60, 90), 10, shade(jit(rng, GREEN), 0.9 + 0.3 * rng.random()), "lance", veins=0)
        for k in range(7, len(p)):
            dots(d, rng, p[k][0], p[k][1], 7, 9, 26, 4, [(180, 62, 150), (204, 90, 172), (150, 44, 126)])


def b_iris(d, rng):
    for i in range(22):
        k = 0.68 + 0.45 * i / 22
        a = rng.gauss(0, 14)
        blade(d, rng, S / 2 + rng.gauss(0, 60) + a * 2, a, rng.uniform(280, 470), rng.uniform(9, 14), shade(jit(rng, (88, 140, 84)), k), curve=rng.gauss(0, 12))
    for i in range(3):
        p = stem(d, rng, S / 2 + rng.gauss(0, 70), rng.gauss(0, 7), rng.uniform(380, 450), 5, (104, 144, 80))
        x, y = p[-1]
        for a in (-70, 0, 70):
            ang = math.radians(a + rng.gauss(0, 8))
            ex, ey = x + math.sin(ang) * 22, y - math.cos(ang) * 16 + 6
            d.ellipse((ex - 13, ey - 11, ex + 13, ey + 11), fill=jit(rng, (240, 206, 30), 0.06, 0) + (255,))


def sapling(d, rng, im, sheet, stems, col):
    """A young tree: a thin stem or two carrying photographed sprays from one of the tree sheets."""
    src = Image.open(f"{OUT}/{sheet}").convert("RGBA")
    for i in range(stems):
        p = stem(d, rng, S / 2 + rng.gauss(0, 50), rng.gauss(0, 9), rng.uniform(330, 440), 6, col, curve=rng.gauss(0, 10))
        for k in range(8):
            q = p[2 + k * 5 // 4]
            t = rng.randrange(4)
            spr = src.crop(((t % 2) * 512, (t // 2) * 512, (t % 2) * 512 + 512, (t // 2) * 512 + 512))
            sz = int(rng.uniform(150, 230) * (1 - 0.05 * k))
            spr = spr.resize((sz, sz), Image.LANCZOS)
            if rng.random() < 0.5:
                spr = spr.transpose(Image.FLIP_LEFT_RIGHT)
            ang = (1 if k % 2 else -1) * rng.uniform(28, 62) if k < 7 else 0
            big = Image.new("RGBA", (2 * sz, 2 * sz), (0, 0, 0, 0))
            big.paste(spr, (sz // 2, 0))
            big = big.rotate(-ang, resample=Image.BICUBIC)
            a = big.getchannel("A").point(lambda v: 255 if v > 100 else 0)
            big.putalpha(a)
            im.alpha_composite(big, (max(0, int(q[0]) - sz), max(0, int(q[1]) - sz))) if q[0] - sz >= 0 and q[1] - sz >= 0 else im.paste(big, (int(q[0]) - sz, int(q[1]) - sz), big)


def b_birch(d, rng, im):
    sapling(d, rng, im, "fol_birch.png", 2, (150, 132, 112))


def b_aspen(d, rng, im):
    sapling(d, rng, im, "fol_bush.png", 2, (112, 100, 70))


def b_willow(d, rng):
    for i in range(6):
        k = 0.75 + 0.35 * i / 6
        p = stem(d, rng, S / 2 + rng.gauss(0, 30), rng.gauss(0, 20), rng.uniform(330, 480), 5, (136, 110, 56), curve=rng.gauss(0, 16))
        for j in range(1, len(p)):
            for sgn in (-1, 1):
                leaf(d, rng, p[j][0], p[j][1], sgn * rng.uniform(26, 56), rng.uniform(64, 96), rng.uniform(6.5, 9), shade(jit(rng, (116, 146, 96)), k * rng.uniform(0.85, 1.15)), "lance", veins=0)


def b_spruce(d, rng):
    for i in range(2):
        x = S / 2 + (i * 2 - 1) * rng.uniform(40, 90)
        h = rng.uniform(300, 460)
        p = stem(d, rng, x, rng.gauss(0, 3), h, 7, (86, 66, 46), curve=0)
        for j in range(1, len(p)):
            f = 1 - j / len(p)
            for sgn in (-1, 1):
                for r in range(2):
                    l = (h * 0.34 * f + 16) * rng.uniform(0.7, 1.1)
                    q = spine(p[j][0], p[j][1] + r * 14, sgn * rng.uniform(72, 104), l, sgn * -24, 8)
                    c = shade(jit(rng, (52, 96, 60)), 0.8 + 0.4 * rng.random())
                    d.line(q, fill=shade(c, 0.7) + (255,), width=3)
                    for m in q:
                        for a in (-50, 50, -130, 130):
                            ang = math.radians(sgn * 90 + a)
                            d.line([m, (m[0] + math.sin(ang) * 9, m[1] - math.cos(ang) * 9)], fill=c + (255,), width=2)


def b_bilberry(d, rng):
    for i in range(30):
        k = 0.7 + 0.45 * i / 30
        p = stem(d, rng, S / 2 + rng.gauss(0, 100), rng.gauss(0, 22), rng.uniform(110, 300), 3, (104, 120, 60), curve=rng.gauss(0, 30))
        for j in range(2, len(p)):
            for sgn in (-1, 1):
                leaf(d, rng, p[j][0], p[j][1], sgn * rng.uniform(40, 80), rng.uniform(20, 30), 8, shade(jit(rng, (70, 124, 56)), k * rng.uniform(0.85, 1.2)), "ovate", veins=0)
            if rng.random() < 0.12:
                d.ellipse((p[j][0] - 6, p[j][1] - 1, p[j][0] + 6, p[j][1] + 11), fill=(40, 46, 96, 255))


def b_sorrel(d, rng):
    for i in range(80):
        x, y = S / 2 + rng.gauss(0, 100), BASE - rng.uniform(20, 120)
        c = shade(jit(rng, (104, 160, 70)), 0.75 + 0.4 * i / 80)
        d.line([(x, y), (x + rng.gauss(0, 8), BASE)], fill=shade(c, 0.75) + (255,), width=2)
        for k in range(3):
            a = math.radians(k * 120 + 90 + rng.uniform(-14, 14))
            px, py = x + math.cos(a) * 12, y + math.sin(a) * 9
            d.pieslice((px - 14, py - 12, px + 14, py + 12), k * 120 + 20, k * 120 + 160, fill=c + (255,))
    for i in range(9):
        p = stem(d, rng, S / 2 + rng.gauss(0, 95), rng.gauss(0, 12), rng.uniform(120, 190), 2, (140, 150, 100))
        daisy(d, rng, p[-1][0], p[-1][1], 12, (224, 220, 222), (220, 200, 90), 5)


def b_deadstalks(d, rng):
    tuft(d, rng, 36, (120, 280), (2.5, 4.5), STRAW, 34, 80, 1.0)
    for i in range(7):
        p = stem(d, rng, 80 + i * 58 + rng.uniform(-22, 22), rng.gauss(0, 12), rng.uniform(300, 470), 4, jit(rng, (126, 100, 66)), curve=rng.gauss(0, 14))
        x, y = p[-1]
        for k in range(9):
            a = math.radians(-64 + 128 * k / 8)
            l = rng.uniform(24, 40)
            ex, ey = x + math.sin(a) * l, y - math.cos(a) * l
            d.line([(x, y), (ex, ey)], fill=(120, 96, 62, 255), width=2)
            dots(d, rng, ex, ey, 3, 3, 4, 3, [(96, 74, 48), (134, 108, 70)])


def b_goosefoot(d, rng):
    for i in range(6):
        p = stem(d, rng, 90 + i * 66 + rng.uniform(-22, 22), rng.gauss(0, 10), rng.uniform(250, 440), 5, (120, 130, 80))
        for k in range(9):
            q = p[1 + k]
            leaf(d, rng, q[0], q[1], (1 if k % 2 else -1) * rng.uniform(40, 70), rng.uniform(46, 84) * (1 - 0.05 * k), 20, shade(jit(rng, (100, 136, 88)), 0.85 + 0.35 * rng.random()), "tooth", veins=2)
        for k in range(9, len(p)):
            dots(d, rng, p[k][0], p[k][1], 6, 8, 12, 3.4, [(140, 156, 110), (120, 138, 96)])


SHEET_A = [a_fescue, a_timothy, a_cocksfoot, a_sedge, a_plantain, a_dandelion, a_white_clover, a_red_clover, a_yarrow, a_thistle, a_dock, a_burdock, a_tansy, a_blue, a_chamomile, a_mugwort]
SHEET_B = [b_reed, b_cattail, b_rush, b_horsetail, b_marigold, b_meadowsweet, b_loosestrife, b_iris, b_birch, b_willow, b_aspen, b_spruce, b_bilberry, b_sorrel, b_deadstalks, b_goosefoot]


def sheet(fns, seed, name):
    out = Image.new("RGBA", (1024, 1024), (0, 0, 0, 0))
    grain_rng = random.Random(seed * 7)
    for k, fn in enumerate(fns):
        rng = random.Random(seed + k * 101)
        im = Image.new("RGBA", (S, S), (0, 0, 0, 0))
        d = ImageDraw.Draw(im)
        if fn in (b_birch, b_aspen):
            fn(d, rng, im)
        else:
            fn(d, rng)
        # fine grain and a little streaking, so that no leaf is one flat colour
        g = Image.effect_noise((S // 4, S), 38).resize((S, S), Image.BICUBIC).filter(ImageFilter.GaussianBlur(1.2))
        g = g.point(lambda v: 128 + (v - 128) * 0.55)
        rgb = ImageChops.overlay(im.convert("RGB"), Image.merge("RGB", (g, g, g)))
        rgb.putalpha(im.getchannel("A"))
        im = rgb
        # nothing may touch the tile's edge: neighbours would bleed into each other in the mips
        m = Image.new("L", (S, S), 0)
        ImageDraw.Draw(m).rectangle((10, 10, S - 11, S - 1), fill=255)
        im.putalpha(ImageChops.multiply(im.getchannel("A"), m))
        small = im.resize((256, 256), Image.LANCZOS)
        a = small.getchannel("A").point(lambda v: 0 if v < 70 else min(255, int(v * 1.25)))
        small.putalpha(a)
        out.paste(small, ((k % 4) * 256, (k // 4) * 256))
        del grain_rng
        grain_rng = None
    out.save(f"{OUT}/{name}", optimize=True)


sheet(SHEET_A, 311, "fol_ground_a.png")
sheet(SHEET_B, 733, "fol_ground_b.png")

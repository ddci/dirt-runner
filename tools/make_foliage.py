#!/usr/bin/env python3
"""Compose the foliage card textures from photographed leaves, twigs and grass blades.

The sprites come from CC0 plant atlases (Poly Haven models, ambientCG atlases); see
assets/textures/SOURCES.txt. The layouts match what the tree and grass meshes expect:
a bough / branch growing up from the bottom centre of the tile, a leafy blob for bushes,
and a 2x2 sheet of ground plants.

usage: make_foliage.py <dir with plants/ and acg/ downloads> <output dir> [preview.png]
"""
import math
import os
import random
import sys

from PIL import Image, ImageChops, ImageDraw

SRC, OUT = sys.argv[1], sys.argv[2]
N = 1024


def atlas(diff, alpha):
    d = Image.open(diff).convert("RGB")
    a = Image.open(alpha).convert("L").resize(d.size)
    d.putalpha(a)
    return d


def ph(name, diff, alpha):
    def f(m):
        for e in ("png", "jpg"):
            p = f"{SRC}/plants/{name}__{m}.{e}"
            if os.path.exists(p):
                return p
        raise FileNotFoundError(name + m)

    return atlas(f(diff), f(alpha))


def acg(name):
    for k in ("1K", "2K"):
        if os.path.exists(f"{SRC}/acg/{name}/{name}_{k}-JPG_Color.jpg"):
            return atlas(f"{SRC}/acg/{name}/{name}_{k}-JPG_Color.jpg", f"{SRC}/acg/{name}/{name}_{k}-JPG_Opacity.jpg")
    raise FileNotFoundError(name)


def sprites(img, rects):
    """Cut sprites out of an atlas: each is trimmed, with its stalk end at the bottom."""
    out = []
    w, h = img.size
    for x0, y0, x1, y1 in rects:
        s = img.crop((int(x0 * w), int(y0 * h), int(x1 * w), int(y1 * h)))
        # drop stray texels of neighbouring UV islands: keep solid alpha only
        a = s.getchannel("A").point(lambda v: 255 if v > 110 else 0)
        box = a.getbbox()
        if not box:
            continue
        s = s.crop(box)
        a = s.getchannel("A")
        # anchor: where the sprite touches its bottom edge
        sw, sh = s.size
        band = a.crop((0, int(sh * 0.96), sw, sh))
        bb = band.getbbox()
        ax = (bb[0] + bb[2]) / 2 if bb else sw / 2
        out.append((s, ax))
    return out


def tinted(s, tint):
    r, g, b, a = s.split()
    r = r.point(lambda v: min(255, int(v * tint[0])))
    g = g.point(lambda v: min(255, int(v * tint[1])))
    b = b.point(lambda v: min(255, int(v * tint[2])))
    return Image.merge("RGBA", (r, g, b, a))


def stamp(canvas, spr, x, y, ang, length, tint=(1, 1, 1), flip=False, squeeze=1.0, clip=None):
    """Draw a sprite with its stalk end at (x, y), pointing `ang` degrees clockwise from straight up."""
    s, ax = spr
    k = length / s.size[1]
    w, h = max(1, int(s.size[0] * k * squeeze)), max(1, int(s.size[1] * k))
    s2 = s.resize((w, h), Image.LANCZOS)
    ax2 = ax * k * squeeze
    if flip:
        s2 = s2.transpose(Image.FLIP_LEFT_RIGHT)
        ax2 = w - ax2
    if tint != (1, 1, 1):
        s2 = tinted(s2, tint)
    r = int(math.hypot(h, w)) + 2
    tmp = Image.new("RGBA", (2 * r, 2 * r), (0, 0, 0, 0))
    tmp.paste(s2, (int(r - ax2), r - h))
    tmp = tmp.rotate(-ang, resample=Image.BICUBIC)
    box = (int(x) - r, int(y) - r)
    if clip is None:
        clip = (0, 0) + canvas.size
    # composite only the part inside the clip rectangle
    x0, y0 = max(box[0], clip[0]), max(box[1], clip[1])
    x1, y1 = min(box[0] + 2 * r, clip[2]), min(box[1] + 2 * r, clip[3])
    if x1 <= x0 or y1 <= y0:
        return
    part = tmp.crop((x0 - box[0], y0 - box[1], x1 - box[0], y1 - box[1]))
    base = canvas.crop((x0, y0, x1, y1))
    canvas.paste(Image.alpha_composite(base, part), (x0, y0))


def line(canvas, pts, width, col):
    d = ImageDraw.Draw(canvas)
    d.line([(int(x), int(y)) for x, y in pts], fill=col + (255,), width=max(1, int(width)), joint="curve")


def polar(x, y, ang, dist):
    a = math.radians(ang)
    return x + math.sin(a) * dist, y - math.cos(a) * dist


FIR = sprites(ph("fir_tree_01", "twig_diff", "twig_alpha"), [(0.19, 0.04, 0.43, 0.31), (0.64, 0.03, 0.95, 0.38), (0.30, 0.40, 0.65, 0.78), (0.63, 0.45, 0.96, 0.84), (0.49, 0.26, 0.64, 0.40), (0.38, 0.28, 0.47, 0.39), (0.52, 0.09, 0.60, 0.23)])
PINE = sprites(ph("pine_tree_01", "twig_diff", "twig_alpha"), [(0.035, 0.05, 0.24, 0.30)])
BIRCH = sprites(ph("shrub_01", "Diffuse", "Alpha"), [(0.49, 0.0, 0.74, 0.50), (0.735, 0.12, 0.90, 0.36), (0.20, 0.41, 0.42, 0.86), (0.70, 0.38, 0.93, 0.76), (0.565, 0.70, 0.67, 0.88)])
BIRCH_Y = sprites(ph("shrub_01", "Diffuse", "Alpha"), [(0.04, 0.07, 0.21, 0.30), (0.02, 0.58, 0.26, 0.93)])
HEART = sprites(ph("shrub_03", "Diffuse", "Alpha"), [(0.31, 0.11, 0.51, 0.35), (0.02, 0.30, 0.31, 0.65), (0.45, 0.37, 0.60, 0.58), (0.48, 0.60, 0.75, 0.94)])
HEART_Y = sprites(ph("shrub_03", "Diffuse", "Alpha"), [(0.05, 0.03, 0.27, 0.30), (0.05, 0.67, 0.25, 0.91), (0.29, 0.62, 0.40, 0.78)])
ROUND = sprites(acg("LeafSet009"), [(0.02 + 0.335 * i, 0.03 + 0.5 * j, 0.31 + 0.335 * i, 0.47 + 0.5 * j) for j in range(2) for i in range(3)])
FERN = sprites(ph("fern_02", "Diffuse", "Alpha"), [(0.09, 0.10, 0.25, 0.95), (0.30, 0.02, 0.45, 0.76), (0.52, 0.02, 0.68, 0.50), (0.51, 0.50, 0.65, 0.96), (0.70, 0.10, 0.86, 0.90)])
BLADE = sprites(acg("Foliage001"), [(c - 0.045, 0.05, c + 0.045, 0.91) for c in (0.06, 0.16, 0.27, 0.36, 0.47, 0.55, 0.66, 0.76)])
SEED = sprites(acg("Foliage002"), [(0.07, 0.14, 0.21, 0.97), (0.36, 0.09, 0.47, 0.97), (0.57, 0.12, 0.72, 0.95), (0.79, 0.07, 0.90, 0.95)])



DRY = sprites(ph("grass_medium_02", "dry_diff", "Alpha"), [(0.03, 0.02, 0.10, 0.96), (0.13, 0.16, 0.24, 0.97), (0.44, 0.06, 0.52, 0.76), (0.66, 0.19, 0.72, 0.90), (0.79, 0.25, 0.85, 0.62), (0.90, 0.02, 0.97, 0.99)])

BARK = (74, 52, 36)


def conifer(seed, sparse=False, tint=(1.0, 1.0, 1.0)):
    """A bough: tiers of side shoots off a central twig, widest at the bottom."""
    rng = random.Random(seed)
    im = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    tiers = 21 if sparse else 27
    passes = [(0.75, 0), (1.0, 1)] if sparse else [(0.6, 0), (0.8, 1), (1.0, 2)]
    for shade, layer in passes:
        for k in range(tiers):
            t = (k + 0.35 * layer / 3 + rng.random() * 0.3) / tiers
            y = 1005 - t * 950
            half = 405 * (1.0 - t) ** 0.8 * rng.uniform(0.82, 1.0) + 26
            for side in (-1, 1):
                a = side * (66 - 16 * t + rng.uniform(-7, 7))
                ex, ey = polar(512, y, a, half)
                if layer == 0:
                    line(im, [(512, y), (ex, ey)], 5 - 3 * t, tuple(int(c * 0.8) for c in BARK))
                n = max(1, int(half / (40 if sparse else 44)))
                for j in range(n + 1):
                    f = (j + rng.random() * 0.6) / (n + 0.6)
                    px, py = polar(512, y, a, half * f)
                    ln = (64 if sparse else 118) * (1.0 - 0.45 * t) * rng.uniform(0.75, 1.1) * (1.0 - 0.3 * f)
                    g = shade * rng.uniform(0.86, 1.1)
                    stamp(im, rng.choice(FIR[4:] if sparse else (FIR[:4] if ln > 80 else FIR)), px, py, a + rng.uniform(-28, 28), ln, (g * tint[0], g * tint[1], g * tint[2]), rng.random() < 0.5)
    line(im, [(512, 1023), (512, 60)], 9, BARK)
    for k in range(12):
        y = 1000 - k * 80
        stamp(im, rng.choice(FIR[:4]), 512, y, rng.uniform(-14, 14), rng.uniform(90, 120) * (0.6 if sparse else 1.0), tint, rng.random() < 0.5)
    return im


def pine(seed):
    """A pine bough: a bare, slightly crooked limb whose side shoots end in tufts of long needles."""
    rng = random.Random(seed)
    im = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    stem = [(512, 1023), (505, 860), (522, 700), (508, 540), (516, 390), (512, 250)]
    tufts = []
    for k in range(15):
        f = (k + rng.random() * 0.7) / 15
        # attach point up the limb, shoot going out and up
        i = min(4, 1 + int(f * 4))
        ax, ay = stem[i][0], stem[i][1] + rng.uniform(-40, 60)
        side = -1 if k % 2 else 1
        a = side * rng.uniform(38, 76)
        d = rng.uniform(150, 400) * (1.0 - 0.45 * f)
        tx, ty = polar(ax, ay, a, d)
        tufts.append((ax, ay, tx, ty, a))
    tufts += [(512, 390, 512, 215, 0.0), (512, 390, 440, 250, -25.0), (512, 390, 585, 255, 25.0)]
    for ax, ay, tx, ty, a in tufts:
        line(im, [(ax, ay), ((ax + tx) / 2, (ay + ty) / 2 + 22), (tx, ty)], 6, BARK)
    line(im, stem, 13, BARK)
    for shade in (0.66, 0.85, 1.0):
        for ax, ay, tx, ty, a in tufts:
            for _ in range(2):
                g = shade * rng.uniform(0.85, 1.1)
                stamp(im, PINE[0], tx + rng.uniform(-18, 18), ty + rng.uniform(-8, 26), a * 0.75 + rng.uniform(-55, 55), rng.uniform(170, 250), (g * 0.88, g, g * 0.82), rng.random() < 0.5)
    return im


def blob_points(rng, circles, n):
    pts = []
    while len(pts) < n:
        cx, cy, r = rng.choice(circles)
        a, d = rng.uniform(0, 6.283), r * math.sqrt(rng.random())
        pts.append((cx + math.cos(a) * d, cy + math.sin(a) * d))
    return pts


def birch(seed, leaves, yellow, tint=(0.8, 0.92, 0.66), count=620, size=(54, 82)):
    """A hanging spray: thin twigs fanning from the bottom centre, leaves along them and drooping."""
    rng = random.Random(seed)
    im = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    twigs = []
    for k in range(9):
        a = -52 + 104 * (k + rng.random() * 0.6) / 9
        length = rng.uniform(640, 960) * (1.0 - 0.2 * abs(a) / 52)
        pts = [(512, 1010)]
        x, y, ang = 512, 1010, a * 0.25
        for s in range(8):
            ang += (a - ang) * 0.45 + rng.uniform(-9, 9)
            x, y = polar(x, y, ang, length / 8)
            pts.append((x, y))
        twigs.append(pts)
        line(im, pts, 4, (60, 44, 34))
        # a side shoot or two
        for _ in range(4):
            i = rng.randrange(2, 8)
            sx, sy = pts[i]
            ex, ey = polar(sx, sy, a + rng.choice((-1, 1)) * rng.uniform(35, 70), rng.uniform(110, 220))
            twigs.append([(sx, sy), ((sx + ex) / 2, (sy + ey) / 2 + 8), (ex, ey)])
            line(im, twigs[-1], 3, (60, 44, 34))
    spots = []
    for pts in twigs:
        for i in range(len(pts) - 1):
            (x0, y0), (x1, y1) = pts[i], pts[i + 1]
            if y0 > 840:
                continue
            for _ in range(7 if len(pts) > 4 else 9):
                f = rng.random()
                spots.append((x0 + (x1 - x0) * f, y0 + (y1 - y0) * f))
    rng.shuffle(spots)
    spots = spots[:count]
    for i, (x, y) in enumerate(spots):
        shade = 0.62 + 0.42 * i / len(spots)
        g = shade * rng.uniform(0.88, 1.1)
        yel = rng.random() < 0.09
        # leaves hang: mostly pointing down and outwards
        ang = 180 + rng.gauss(0, 55) + (x - 512) * 0.06
        col = (g, g, g) if yel else (g * tint[0], g * tint[1], g * tint[2])
        stamp(im, rng.choice(yellow if yel else leaves), x + rng.uniform(-10, 10), y + rng.uniform(-6, 10), ang, rng.uniform(*size), col, rng.random() < 0.5)
    return im


def bush(seed, leaves, tint, berries=False, pinnate=False):
    rng = random.Random(seed)
    im = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    circles = [(512, 560, 330), (300, 640, 230), (730, 650, 240), (420, 330, 220), (650, 300, 210), (520, 800, 230)]
    if pinnate:
        # compound leaves: a rachis with paired narrow leaflets
        pts = blob_points(rng, circles, 150)
        for i, (x, y) in enumerate(pts):
            shade = 0.55 + 0.5 * i / len(pts)
            a = rng.uniform(0, 360)
            ln = rng.uniform(120, 190)
            ex, ey = polar(x, y, a, ln)
            line(im, [(x, y), (ex, ey)], 2, (70, 80, 40))
            n = rng.randrange(5, 8)
            for j in range(n):
                f = (j + 0.6) / n
                px, py = polar(x, y, a, ln * f)
                g = shade * rng.uniform(0.9, 1.08)
                for side in (-1, 1):
                    stamp(im, rng.choice(leaves), px, py, a + side * rng.uniform(52, 72), ln * 0.36 * (1.0 - 0.35 * f), (g * tint[0], g * tint[1], g * tint[2]), side < 0, squeeze=0.5)
            g = shade
            stamp(im, rng.choice(leaves), ex, ey, a, ln * 0.3, (g * tint[0], g * tint[1], g * tint[2]), squeeze=0.5)
    else:
        pts = blob_points(rng, circles, 900)
        for i, (x, y) in enumerate(pts):
            shade = 0.5 + 0.55 * i / len(pts)
            g = shade * rng.uniform(0.88, 1.1)
            stamp(im, rng.choice(leaves), x, y, rng.uniform(0, 360), rng.uniform(50, 78), (g * tint[0], g * tint[1], g * tint[2]), rng.random() < 0.5)
    if berries:
        d = ImageDraw.Draw(im)
        for cx, cy in blob_points(rng, circles, 34):
            for _ in range(rng.randrange(9, 16)):
                bx, by = cx + rng.gauss(0, 15), cy + rng.gauss(0, 13)
                r = rng.uniform(6, 9)
                d.ellipse((bx - r, by - r, bx + r, by + r), fill=(170, 30, 16, 255))
                d.ellipse((bx - r * 0.5, by - r * 0.6, bx, by - r * 0.1), fill=(225, 80, 50, 255))
    return im


def ground_plants(seed):
    rng = random.Random(seed)
    im = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    H = N // 2
    # --- a tuft of meadow grass (top left)
    clip = (0, 0, H, H)
    for i in range(150):
        shade = 0.55 + 0.5 * i / 74
        g = shade * rng.uniform(0.85, 1.1)
        a = rng.gauss(0, 27)
        stamp(im, rng.choice(BLADE), 256 + rng.gauss(0, 46) + a * 1.2, 506, a, rng.uniform(210, 440), (g * 0.86, g * 0.95, g * 0.72), rng.random() < 0.5, squeeze=rng.uniform(0.3, 0.5), clip=clip)
    # --- tall grass gone to seed (top right)
    clip = (H, 0, N, H)
    for i in range(110):
        shade = 0.6 + 0.45 * i / 52
        g = shade * rng.uniform(0.9, 1.1)
        a = rng.gauss(0, 15)
        stamp(im, rng.choice(BLADE), 768 + rng.gauss(0, 38) + a, 506, a, rng.uniform(300, 480), (g * 0.9, g * 0.95, g * 0.7), rng.random() < 0.5, squeeze=rng.uniform(0.26, 0.42), clip=clip)
    for i in range(17):
        a = rng.gauss(0, 12)
        stamp(im, rng.choice(SEED), 768 + rng.gauss(0, 55) + a * 1.5, 506, a, rng.uniform(430, 498), (1.0, 1.0, 0.95), rng.random() < 0.5, clip=clip)
    # --- a fern (bottom left)
    clip = (0, H, H, N)
    order = sorted(range(15), key=lambda k: -abs(k - 7))
    for k in order:
        a = -82 + 164 * k / 14 + rng.uniform(-6, 6)
        g = (0.62 + 0.4 * (1.0 - abs(k - 7) / 7)) * rng.uniform(0.9, 1.08)
        stamp(im, rng.choice(FERN), 256 + a * 0.35, 1016, a, rng.uniform(330, 470) * (1.0 - 0.25 * abs(a) / 82), (g * 0.9, g, g * 0.8), rng.random() < 0.5, squeeze=1.25, clip=clip)
    # --- fireweed in flower (bottom right)
    clip = (H, H, N, N)
    d = ImageDraw.Draw(im)
    for i in range(7):
        x = 590 + i * 58 + rng.uniform(-14, 14)
        lean = rng.uniform(-7, 7)
        top = rng.uniform(380, 480)
        tx, ty = polar(x, 1016, lean, top)
        line(im, [(x, 1016), (tx, ty)], 5, (70, 95, 45))
        # narrow leaves up the lower stem
        for j in range(10):
            f = 0.1 + 0.48 * j / 10
            px, py = polar(x, 1016, lean, top * f)
            g = rng.uniform(0.75, 1.0)
            stamp(im, rng.choice(BLADE), px, py, lean + (1 if j % 2 else -1) * rng.uniform(70, 115), rng.uniform(40, 62), (g * 0.8, g * 0.95, g * 0.62), squeeze=2.0, clip=clip)
        # the flower spike: open blossoms below, buds towards the tip
        for j in range(46):
            f = 0.6 + 0.4 * j / 46
            px, py = polar(x, 1016, lean, top * f)
            spread = 26 * (1.0 - (f - 0.6) / 0.42) + 4
            bx, by = px + rng.gauss(0, spread * 0.5), py + rng.gauss(0, 5)
            r = rng.uniform(5, 9) * (1.15 - (f - 0.6))
            pink = rng.choice([(196, 62, 140), (214, 88, 160), (176, 48, 122), (224, 112, 176)])
            if not (clip[0] <= bx < clip[2] and clip[1] <= by < clip[3]):
                continue
            d.ellipse((bx - r, by - r * 0.8, bx + r, by + r * 0.8), fill=pink + (255,))
            d.ellipse((bx - r * 0.22, by - r * 0.22, bx + r * 0.22, by + r * 0.22), fill=(236, 170, 205, 255))
    return im


def ground_plants2(seed):
    """More of what grows at a roadside: nettles, cow parsley, a low rosette with buttercups, wispy bent grass."""
    rng = random.Random(seed)
    im = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    H = N // 2
    d = ImageDraw.Draw(im)
    # --- nettles and dock: upright stems with opposite toothed leaves (top left)
    clip = (0, 0, H, H)
    for i in range(6):
        x = 60 + i * 78 + rng.uniform(-14, 14)
        lean = rng.uniform(-9, 9)
        top = rng.uniform(300, 470)
        tx, ty = polar(x, 508, lean, top)
        line(im, [(x, 508), (tx, ty)], 4, (64, 84, 40))
        n = rng.randrange(6, 9)
        for j in range(n):
            f = 0.14 + 0.86 * j / (n - 1)
            px, py = polar(x, 508, lean, top * f)
            g = (0.62 + 0.4 * f) * rng.uniform(0.9, 1.08)
            size = rng.uniform(70, 104) * (1.0 - 0.45 * f)
            for side in (-1, 1):
                stamp(im, rng.choice(BIRCH), px, py, lean + side * rng.uniform(58, 96), size, (g * 0.68, g * 0.86, g * 0.5), side < 0, clip=clip)
        stamp(im, rng.choice(BIRCH), tx, ty + 6, lean, 48, (0.72, 0.9, 0.55), clip=clip)
    # --- cow parsley: tall thin stalks, flat white flower heads (top right)
    clip = (H, 0, N, H)
    for i in range(14):
        a = rng.gauss(0, 20)
        g = rng.uniform(0.75, 1.0)
        stamp(im, rng.choice(FERN), 768 + rng.gauss(0, 60), 508, a, rng.uniform(130, 230), (g * 0.8, g * 0.95, g * 0.6), rng.random() < 0.5, squeeze=1.5, clip=clip)
    for i in range(7):
        x = 600 + i * 56 + rng.uniform(-16, 16)
        lean = rng.uniform(-8, 8)
        top = rng.uniform(330, 470)
        tx, ty = polar(x, 508, lean, top)
        line(im, [(x, 508), (tx, ty)], 3, (88, 110, 60))
        # the umbel: rays to a flat-topped cluster of tiny flowers
        rays = rng.randrange(7, 11)
        for k in range(rays):
            ra = -70 + 140 * k / (rays - 1)
            ex, ey = polar(tx, ty, lean + ra, rng.uniform(26, 40) * (1.0 - 0.35 * abs(ra) / 70))
            if not (clip[0] + 8 <= ex < clip[2] - 8 and clip[1] + 8 <= ey < clip[3]):
                continue
            line(im, [(tx, ty), (ex, ey)], 1, (110, 130, 80))
            for _ in range(7):
                bx, by = ex + rng.gauss(0, 4.5), ey + rng.gauss(0, 3)
                r = rng.uniform(2.2, 3.6)
                c = rng.choice([(168, 166, 152), (154, 154, 142), (176, 176, 166)])
                d.ellipse((bx - r, by - r, bx + r, by + r), fill=c + (255,))
    # --- a low rosette of broad leaves with buttercups and clover heads (bottom left)
    clip = (0, H, H, N)
    for i in range(46):
        a = rng.uniform(-88, 88)
        g = (0.6 + 0.45 * i / 46) * rng.uniform(0.9, 1.08)
        stamp(im, rng.choice(ROUND + HEART), 256 + rng.gauss(0, 70), 1018, a, rng.uniform(80, 150) * (1.0 - 0.3 * abs(a) / 88), (g * 0.6, g * 0.82, g * 0.45), rng.random() < 0.5, squeeze=0.8, clip=clip)
    for i in range(9):
        x = 256 + rng.gauss(0, 95)
        top = rng.uniform(170, 290)
        lean = rng.gauss(0, 14)
        tx, ty = polar(x, 1016, lean, top)
        if not (clip[0] + 14 <= tx < clip[2] - 14 and ty > clip[1] + 14):
            continue
        line(im, [(x, 1016), (tx, ty)], 2, (80, 110, 50))
        if i % 3 == 0:
            # clover: a soft pink-white ball
            for _ in range(22):
                bx, by = tx + rng.gauss(0, 6), ty + rng.gauss(0, 5)
                d.ellipse((bx - 3, by - 3, bx + 3, by + 3), fill=rng.choice([(214, 150, 190), (232, 196, 216), (196, 120, 170)]) + (255,))
        else:
            # buttercup: five glossy yellow petals
            for k in range(5):
                pa = k * 72 + rng.uniform(-10, 10)
                bx, by = polar(tx, ty, pa, 6.5)
                d.ellipse((bx - 5.5, by - 5.5, bx + 5.5, by + 5.5), fill=(236, 196, 28, 255))
            d.ellipse((tx - 3, ty - 3, tx + 3, ty + 3), fill=(190, 140, 20, 255))
    # --- wispy bent grass: a few thin blades and airy seed panicles (bottom right)
    clip = (H, H, N, N)
    for i in range(26):
        a = rng.gauss(0, 24)
        g = (0.6 + 0.4 * i / 26) * rng.uniform(0.88, 1.08)
        stamp(im, rng.choice(BLADE), 768 + rng.gauss(0, 50) + a, 1018, a, rng.uniform(170, 330), (g * 0.84, g * 0.95, g * 0.68), rng.random() < 0.5, squeeze=rng.uniform(0.5, 0.8), clip=clip)
    for i in range(9):
        a = rng.gauss(0, 22)
        stamp(im, rng.choice(DRY), 768 + rng.gauss(0, 60) + a, 1018, a, rng.uniform(230, 400), (1.0, 1.0, 0.92), rng.random() < 0.5, squeeze=0.8, clip=clip)
    for i in range(8):
        a = rng.gauss(0, 17)
        stamp(im, rng.choice(SEED), 768 + rng.gauss(0, 75) + a * 1.6, 1018, a, rng.uniform(380, 500), (0.95, 1.0, 0.85), rng.random() < 0.5, squeeze=0.75, clip=clip)
    return im


DANDELION = sprites(ph("dandelion_01", "Diffuse", "Alpha"), [(0.56, 0.01, 0.78, 0.25), (0.80, 0.01, 0.995, 0.24)])


def flower_head(d, kind, x, y, r, rng):
    """A small flower seen slightly from the side, drawn at (x, y) with radius r."""
    if kind == "daisy":
        for k in range(11):
            a = math.radians(k * 360 / 11 + rng.uniform(-8, 8))
            px, py = x + math.cos(a) * r * 0.62, y + math.sin(a) * r * 0.45
            d.ellipse((px - r * 0.42, py - r * 0.3, px + r * 0.42, py + r * 0.3), fill=rng.choice([(204, 204, 196), (190, 190, 182), (212, 212, 206)]) + (255,))
        d.ellipse((x - r * 0.32, y - r * 0.26, x + r * 0.32, y + r * 0.26), fill=(226, 180, 30, 255))
    elif kind == "poppy":
        for k in range(4):
            a = math.radians(k * 90 + rng.uniform(-20, 20))
            px, py = x + math.cos(a) * r * 0.45, y + math.sin(a) * r * 0.32
            d.ellipse((px - r * 0.62, py - r * 0.5, px + r * 0.62, py + r * 0.5), fill=rng.choice([(196, 28, 18), (214, 42, 24), (176, 20, 14)]) + (255,))
        d.ellipse((x - r * 0.22, y - r * 0.2, x + r * 0.22, y + r * 0.2), fill=(28, 18, 20, 255))
    elif kind == "blue":
        for k in range(9):
            a = math.radians(k * 40 + rng.uniform(-10, 10))
            px, py = x + math.cos(a) * r * 0.6, y + math.sin(a) * r * 0.42
            d.ellipse((px - r * 0.3, py - r * 0.26, px + r * 0.3, py + r * 0.26), fill=rng.choice([(70, 96, 196), (88, 110, 214), (58, 78, 170)]) + (255,))
        d.ellipse((x - r * 0.25, y - r * 0.2, x + r * 0.25, y + r * 0.2), fill=(60, 44, 120, 255))
    else:
        for k in range(5):
            a = math.radians(k * 72 + rng.uniform(-10, 10))
            px, py = x + math.cos(a) * r * 0.5, y + math.sin(a) * r * 0.36
            d.ellipse((px - r * 0.46, py - r * 0.38, px + r * 0.46, py + r * 0.38), fill=(238, 200, 30, 255))
        d.ellipse((x - r * 0.2, y - r * 0.18, x + r * 0.2, y + r * 0.18), fill=(196, 146, 20, 255))


def ground_plants3(seed):
    """Meadow sward: blades standing shoulder to shoulder right across the card, so that neighbouring
    cards knit into one field; two of the tiles carry wildflowers."""
    rng = random.Random(seed)
    im = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    H = N // 2

    def sward(x0, y0, count, dry_share, seeds, tint, tall=(190, 430)):
        clip = (x0, y0 - H, x0 + H, y0)
        order = []
        for i in range(count):
            order.append(("dry" if rng.random() < dry_share else "blade", rng.uniform(14, H - 14)))
        for i, (kind, bx) in enumerate(order):
            shade = 0.5 + 0.55 * i / count
            g = shade * rng.uniform(0.86, 1.1)
            a = rng.gauss(0, 13)
            ln = rng.uniform(*tall) * (0.72 + 0.28 * shade)
            if kind == "dry":
                stamp(im, rng.choice(DRY), x0 + bx, y0 - 2, a, ln, (1.0, 0.98, 0.86), rng.random() < 0.5, squeeze=0.24, clip=clip)
            else:
                stamp(im, rng.choice(BLADE), x0 + bx, y0 - 2, a, ln, (g * tint[0], g * tint[1], g * tint[2]), rng.random() < 0.5, squeeze=rng.uniform(0.2, 0.34), clip=clip)
        for i in range(seeds):
            a = rng.gauss(0, 10)
            stamp(im, rng.choice(SEED), x0 + rng.uniform(30, H - 30), y0 - 2, a, rng.uniform(380, 500), (0.96, 1.0, 0.86), rng.random() < 0.5, squeeze=0.6, clip=clip)
        return clip

    # --- green sward (top left) and the same going to seed and straw (top right)
    sward(0, H, 300, 0.07, 6, (0.84, 0.95, 0.68))
    sward(H, H, 250, 0.4, 14, (0.95, 0.98, 0.66))
    # --- sward with daisies and yellow flowers (bottom left)
    d = ImageDraw.Draw(im)
    clip = sward(0, N, 190, 0.1, 2, (0.82, 0.95, 0.66), tall=(170, 330))
    for i in range(15):
        x = rng.uniform(40, H - 40)
        top = rng.uniform(250, 440)
        lean = rng.gauss(0, 9)
        tx, ty = polar(x, N - 2, lean, top)
        line(im, [(x, N - 2), (tx, ty)], 2, (92, 124, 60))
        if i % 4 == 3:
            stamp(im, rng.choice(DANDELION), tx, ty + 15, rng.uniform(-25, 25), 34, clip=clip)
        else:
            flower_head(d, "daisy" if i % 4 else "yellow", tx, ty, rng.uniform(11, 15), rng)
    # --- sward with poppies and a few blue flowers (bottom right)
    clip = sward(H, N, 190, 0.16, 3, (0.86, 0.95, 0.66), tall=(170, 330))
    for i in range(11):
        x = H + rng.uniform(40, H - 40)
        top = rng.uniform(260, 450)
        lean = rng.gauss(0, 10)
        tx, ty = polar(x, N - 2, lean, top)
        line(im, [(x, N - 2), (tx, ty)], 2, (86, 116, 58))
        flower_head(d, "blue" if i % 4 == 0 else "poppy", tx, ty, rng.uniform(13, 18) if i % 4 else 11, rng)
    return im



# ---------------------------------------------------------------------------------------------
# Sprig sheets: four small sprays per texture (2 x 2 tiles), each growing up from the bottom centre
# of its tile. The tree meshes hang hundreds of these on real branches, so leaves and needles keep
# their true size instead of being stretched over one big card.
# ---------------------------------------------------------------------------------------------
T = N // 2


def tiles(draw):
    im = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    for k in range(4):
        x0, y0 = (k % 2) * T, (k // 2) * T
        draw(im, k, x0, y0, (x0 + 5, y0 + 5, x0 + T - 5, y0 + T - 5))
    return im


def spruce_sprigs(seed, tint=(1.0, 1.0, 1.0), sparse=False):
    """Branchlets of a spruce: a thin twig feathered with needle shoots; two flat ones, a drooping one, a tip."""
    rng = random.Random(seed)

    def draw(im, k, x0, y0, clip):
        bx, by = x0 + T / 2, y0 + T - 8
        length = T - 30
        bend = [0, 9, -7, 0][k]
        pts = [(bx, by)]
        ang = bend * 0.3
        x, y = bx, by
        for s in range(10):
            ang += bend * 0.12 + rng.uniform(-3, 3)
            x, y = polar(x, y, ang, length / 10)
            pts.append((x, y))
        line(im, pts, 4, tuple(int(c * 0.75) for c in BARK))
        for shade, layer in ((0.62, 0), (0.82, 1), (1.0, 2)):
            n = 9 if sparse else 13
            for j in range(n):
                f = (j + 0.3 * layer + rng.random() * 0.5) / n
                i = min(int(f * 10), 9)
                px = pts[i][0] + (pts[i + 1][0] - pts[i][0]) * (f * 10 - i)
                py = pts[i][1] + (pts[i + 1][1] - pts[i][1]) * (f * 10 - i)
                reach = (0.33 if k != 2 else 0.24) * T * (1.0 - 0.72 * f) + 16
                for side in (-1, 1):
                    a = side * (58 - 22 * f + rng.uniform(-10, 10)) + bend
                    ln = reach * rng.uniform(0.8, 1.15)
                    g = shade * rng.uniform(0.86, 1.08)
                    stamp(im, rng.choice(FIR[4:] if sparse or ln < 60 else FIR[:4]), px, py, a, ln, (g * tint[0], g * tint[1], g * tint[2]), rng.random() < 0.5, clip=clip)
            # shoots lying along the twig itself
            for j in range(5):
                f = (j + rng.random()) / 5
                i = min(int(f * 10), 9)
                g = shade * rng.uniform(0.9, 1.08)
                stamp(im, rng.choice(FIR[4:]), pts[i][0], pts[i][1], rng.uniform(-22, 22), rng.uniform(48, 74), (g * tint[0], g * tint[1], g * tint[2]), rng.random() < 0.5, clip=clip)

    return tiles(draw)


def pine_sprigs(seed):
    """Tufts of long pine needles at the end of a bare twig."""
    rng = random.Random(seed)

    def draw(im, k, x0, y0, clip):
        bx, by = x0 + T / 2, y0 + T - 6
        stem = rng.uniform(150, 215)
        lean = rng.uniform(-8, 8)
        tx, ty = polar(bx, by, lean, stem)
        ends = [(tx, ty, lean)]
        line(im, [(bx, by), (tx, ty)], 7, BARK)
        for side in (-1, 1):
            for _ in range(1 + (k % 2)):
                f = rng.uniform(0.35, 0.8)
                sx, sy = polar(bx, by, lean, stem * f)
                a = lean + side * rng.uniform(34, 62)
                ex, ey = polar(sx, sy, a, rng.uniform(80, 135))
                line(im, [(sx, sy), (ex, ey)], 5, BARK)
                ends.append((ex, ey, a))
        for shade in (0.6, 0.8, 1.0):
            for ex, ey, a in ends:
                for _ in range(3):
                    g = shade * rng.uniform(0.86, 1.08)
                    stamp(im, PINE[0], ex + rng.uniform(-8, 8), ey + rng.uniform(4, 22), a * 0.8 + rng.uniform(-48, 48), rng.uniform(150, 205), (g * 0.9, g, g * 0.84), rng.random() < 0.5, clip=clip)

    return tiles(draw)


def leaf_sprigs(seed, leaves, yellow, tint, size=(40, 58), count=84, berries=False, pinnate=False):
    """A leafy twig: a thin shoot with side shoots, leaves on short stalks all along them."""
    rng = random.Random(seed)

    def draw(im, k, x0, y0, clip):
        bx, by = x0 + T / 2, y0 + T - 6
        shoots = []
        main = [(bx, by)]
        x, y, ang = bx, by, rng.uniform(-6, 6)
        for s in range(8):
            ang += rng.uniform(-9, 9)
            x, y = polar(x, y, ang, (T - 60) / 8)
            main.append((x, y))
        shoots.append(main)
        for j in range(5):
            i = 1 + j
            sx, sy = main[i]
            a = (1 if j % 2 else -1) * rng.uniform(34, 62)
            ln = rng.uniform(90, 170) * (1.0 - 0.07 * j)
            ex, ey = polar(sx, sy, a, ln)
            shoots.append([(sx, sy), ((sx + ex) / 2 + rng.uniform(-6, 6), (sy + ey) / 2 + 6), (ex, ey)])
        for sh in shoots:
            line(im, sh, 3, (58, 42, 32))
        spots = []
        for sh in shoots:
            for i in range(len(sh) - 1):
                (ax, ay), (cx, cy) = sh[i], sh[i + 1]
                if ay > by - 50:
                    continue
                for _ in range(9 if len(sh) > 4 else 16):
                    f = rng.random()
                    spots.append((ax + (cx - ax) * f, ay + (cy - ay) * f, math.degrees(math.atan2(cx - ax, -(cy - ay)))))
        rng.shuffle(spots)
        spots = spots[:count]
        if pinnate:
            for i, (px, py, a0) in enumerate(spots[:11]):
                shade = 0.6 + 0.45 * i / 11
                a = a0 + rng.choice((-1, 1)) * rng.uniform(35, 80)
                ln = rng.uniform(105, 150)
                ex, ey = polar(px, py, a, ln)
                line(im, [(px, py), (ex, ey)], 2, (70, 80, 40))
                n = rng.randrange(5, 8)
                for j in range(n):
                    f = (j + 0.6) / n
                    qx, qy = polar(px, py, a, ln * f)
                    g = shade * rng.uniform(0.9, 1.08)
                    for side in (-1, 1):
                        stamp(im, rng.choice(leaves), qx, qy, a + side * rng.uniform(52, 72), ln * 0.4 * (1.0 - 0.35 * f), (g * tint[0], g * tint[1], g * tint[2]), side < 0, squeeze=0.5, clip=clip)
                stamp(im, rng.choice(leaves), ex, ey, a, ln * 0.32, (shade * tint[0], shade * tint[1], shade * tint[2]), squeeze=0.5, clip=clip)
        else:
            for i, (px, py, a0) in enumerate(spots):
                shade = 0.58 + 0.46 * i / len(spots)
                g = shade * rng.uniform(0.88, 1.1)
                yel = yellow and rng.random() < 0.06
                a = a0 + rng.choice((-1, 1)) * rng.uniform(25, 95)
                col = (g, g, g) if yel else (g * tint[0], g * tint[1], g * tint[2])
                stamp(im, rng.choice(yellow if yel else leaves), px, py, a, rng.uniform(*size), col, rng.random() < 0.5, clip=clip)
        if berries:
            d = ImageDraw.Draw(im)
            for _ in range(2 + k % 2):
                cx, cy, _a = rng.choice(spots)
                for _ in range(rng.randrange(10, 18)):
                    qx, qy = cx + rng.gauss(0, 11), cy + rng.gauss(0, 10)
                    r = rng.uniform(4.5, 6.5)
                    if clip[0] + 8 < qx < clip[2] - 8 and clip[1] + 8 < qy < clip[3] - 8:
                        d.ellipse((qx - r, qy - r, qx + r, qy + r), fill=(170, 30, 16, 255))
                        d.ellipse((qx - r * 0.5, qy - r * 0.6, qx, qy - r * 0.1), fill=(225, 80, 50, 255))

    return tiles(draw)


LAYERS = {
    "spruce": lambda: spruce_sprigs(111),
    "spruce_far": lambda: conifer(12),
    "larch": lambda: spruce_sprigs(113, tint=(1.3, 1.28, 0.8), sparse=True),
    "pine": lambda: pine_sprigs(121),
    "birch": lambda: leaf_sprigs(131, BIRCH, BIRCH_Y, (0.86, 0.95, 0.72)),
    "bush": lambda: leaf_sprigs(141, ROUND + HEART[:2], HEART_Y, (0.74, 0.86, 0.62), size=(46, 62), count=64),
    "rowan": lambda: leaf_sprigs(151, ROUND, None, (0.62, 0.8, 0.5), berries=True, pinnate=True),
    "grass_card": lambda: ground_plants(61),
    "grass_card2": lambda: ground_plants2(71),
    "grass_card3": lambda: ground_plants3(81),
}

os.makedirs(OUT, exist_ok=True)
sheet = Image.new("RGB", (5 * 512, 2 * 512), (70, 70, 80))
for i, (name, fn) in enumerate(LAYERS.items()):
    im = fn()
    im.save(f"{OUT}/fol_{name}.png", optimize=True)
    small = im.resize((512, 512), Image.LANCZOS)
    sheet.paste(small, ((i % 5) * 512, (i // 5) * 512), small)
    print(name, os.path.getsize(f"{OUT}/fol_{name}.png") // 1024, "KiB")
if len(sys.argv) > 3:
    sheet.save(sys.argv[3])

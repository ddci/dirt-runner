#!/usr/bin/env python3
"""Turn scanned CC0 models (Poly Haven glTF downloads) into the game's own mesh and texture files.

For every model listed in ITEMS it writes
  assets/scans/<name>.tm          three levels of detail, quantised vertices
  assets/scans/<mat>_a.jpg|.png   colour (PNG with coverage for cut-out plants)
  assets/scans/<mat>_n.jpg        normal x, normal y (flipped), roughness
  assets/scans/<mat>_h.jpg        ambient occlusion
and src/scan_gen.rs, the table the game embeds them through.

usage: import_scans.py <dir with models/<name>/<name>.gltf> <repo root>
needs: numpy, pillow, pymeshlab
"""
import json
import os
import struct
import sys

import numpy as np
from PIL import Image

SRC, ROOT = sys.argv[1], sys.argv[2]
OUT = f"{ROOT}/assets/scans"
TEX = 1024
os.makedirs(OUT, exist_ok=True)

CT = {5120: np.int8, 5121: np.uint8, 5122: np.int16, 5123: np.uint16, 5125: np.uint32, 5126: np.float32}
NC = {"SCALAR": 1, "VEC2": 2, "VEC3": 3, "VEC4": 4, "MAT4": 16}


def load_gltf(path):
    g = json.load(open(path))
    base = os.path.dirname(path)
    bufs = [np.fromfile(os.path.join(base, b["uri"]), dtype=np.uint8) for b in g["buffers"]]

    def acc(i):
        a = g["accessors"][i]
        bv = g["bufferViews"][a["bufferView"]]
        dt = np.dtype(CT[a["componentType"]])
        n = NC[a["type"]]
        off = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
        stride = bv.get("byteStride", 0)
        buf = bufs[bv["buffer"]]
        if stride and stride != dt.itemsize * n:
            raw = np.lib.stride_tricks.as_strided(buf[off:], shape=(a["count"], dt.itemsize * n), strides=(stride, 1))
            return np.ascontiguousarray(raw).view(dt).reshape(a["count"], n)
        return buf[off:off + a["count"] * dt.itemsize * n].view(dt).reshape(a["count"], n)

    def mat_of(node):
        if "matrix" in node:
            return np.array(node["matrix"], dtype=np.float64).reshape(4, 4).T
        m = np.eye(4)
        if "scale" in node:
            m = np.diag(list(node["scale"]) + [1.0]) @ m
        if "rotation" in node:
            x, y, z, w = node["rotation"]
            r = np.array([[1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w), 0], [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w), 0], [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y), 0], [0, 0, 0, 1]])
            m = r @ m
        if "translation" in node:
            t = np.eye(4)
            t[:3, 3] = node["translation"]
            m = t @ m
        return m

    prims = []

    def visit(ni, parent):
        node = g["nodes"][ni]
        m = parent @ mat_of(node)
        if "mesh" in node:
            for p in g["meshes"][node["mesh"]]["primitives"]:
                at = p["attributes"]
                pos = acc(at["POSITION"]).astype(np.float64)
                pos = (np.c_[pos, np.ones(len(pos))] @ m.T)[:, :3]
                nrm = acc(at["NORMAL"]).astype(np.float64) @ np.linalg.inv(m[:3, :3])
                nrm /= np.maximum(np.linalg.norm(nrm, axis=1, keepdims=True), 1e-9)
                uv = acc(at["TEXCOORD_0"]).astype(np.float64)
                idx = acc(p["indices"]).astype(np.int64).reshape(-1, 3)
                if np.linalg.det(m[:3, :3]) < 0:
                    idx = idx[:, ::-1]
                prims.append(dict(node=node.get("name", ""), mat=p.get("material", 0), pos=pos, nrm=nrm, uv=uv, idx=idx))
        for c in node.get("children", []):
            visit(c, m)

    for n in g["scenes"][g.get("scene", 0)]["nodes"]:
        visit(n, np.eye(4))
    mats = []
    for m in g.get("materials", []):
        def tex(t):
            return g["images"][g["textures"][t["index"]]["source"]]["uri"] if t else None
        pbr = m.get("pbrMetallicRoughness", {})
        mats.append(dict(name=m.get("name"), color=tex(pbr.get("baseColorTexture")), arm=tex(pbr.get("metallicRoughnessTexture")), normal=tex(m.get("normalTexture")), cutout=m.get("alphaMode", "OPAQUE") != "OPAQUE"))
    return prims, mats


# ---------------------------------------------------------------- geometry
def weld(pos, tol=1e-5):
    key = np.round(pos / tol).astype(np.int64)
    _, first, inv = np.unique(key, axis=0, return_index=True, return_inverse=True)
    return first, inv.reshape(-1)


def smooth_normals(pos, idx):
    """Area-weighted normals, shared by all vertices at one position (so seams do not show)."""
    _, inv = weld(pos)
    fn = np.cross(pos[idx[:, 1]] - pos[idx[:, 0]], pos[idx[:, 2]] - pos[idx[:, 0]])
    acc = np.zeros((inv.max() + 1, 3))
    for k in range(3):
        np.add.at(acc, inv[idx[:, k]], fn)
    n = acc[inv]
    return n / np.maximum(np.linalg.norm(n, axis=1, keepdims=True), 1e-12)


def compact(pos, nrm, uv, idx):
    used = np.unique(idx)
    remap = np.full(len(pos), -1, dtype=np.int64)
    remap[used] = np.arange(len(used))
    return pos[used], nrm[used], uv[used], remap[idx]


def decimate(pos, uv, idx, target):
    """Quadric edge collapse that keeps the texture coordinates. Returns pos, nrm, uv, idx."""
    if len(idx) <= target:
        return pos, smooth_normals(pos, idx), uv, idx
    import pymeshlab as ml
    import tempfile
    # one vertex per position: the seams live in the per-corner texture coordinates
    first, inv = weld(pos)
    uvk = np.round(uv * 65536).astype(np.int64)
    _, ufirst, uinv = np.unique(uvk, axis=0, return_index=True, return_inverse=True)
    uinv = uinv.reshape(-1)
    with tempfile.TemporaryDirectory() as tmp:
        Image.new("RGB", (4, 4)).save(f"{tmp}/t.png")
        open(f"{tmp}/m.mtl", "w").write("newmtl m\nmap_Kd t.png\n")
        with open(f"{tmp}/m.obj", "w") as f:
            f.write("mtllib m.mtl\nusemtl m\n")
            np.savetxt(f, pos[first], fmt="v %.6f %.6f %.6f")
            np.savetxt(f, uv[ufirst] * np.array([1.0, -1.0]) + np.array([0.0, 1.0]), fmt="vt %.6f %.6f")
            fv = inv[idx] + 1
            ft = uinv[idx] + 1
            np.savetxt(f, np.c_[fv[:, 0], ft[:, 0], fv[:, 1], ft[:, 1], fv[:, 2], ft[:, 2]], fmt="f %d/%d %d/%d %d/%d")
        ms = ml.MeshSet()
        ms.load_new_mesh(f"{tmp}/m.obj")
    ms.meshing_remove_duplicate_faces()
    ms.meshing_remove_null_faces()
    ms.meshing_decimation_quadric_edge_collapse_with_texture(targetfacenum=int(target), qualitythr=0.4, extratcoordw=1.0, preserveboundary=True, optimalplacement=True, preservenormal=True)
    cm = ms.current_mesh()
    v = cm.vertex_matrix()
    f = cm.face_matrix().astype(np.int64)
    w = cm.wedge_tex_coord_matrix().reshape(-1, 2).copy()
    w[:, 1] = 1.0 - w[:, 1]
    # split the vertices again wherever a corner has its own texture coordinate
    corner = np.c_[f.reshape(-1, 1), np.round(w * 8192).astype(np.int64)]
    _, firstc, invc = np.unique(corner, axis=0, return_index=True, return_inverse=True)
    npos = v[f.reshape(-1)[firstc]]
    nuv = w[firstc]
    nidx = invc.reshape(-1, 3)
    return npos, smooth_normals(npos, nidx), nuv, nidx


def islands(pos, idx):
    """Label each triangle with the connected piece it belongs to."""
    _, inv = weld(pos, 1e-4)
    tri = inv[idx]
    lab = np.arange(inv.max() + 1)
    while True:
        m = np.minimum(np.minimum(lab[tri[:, 0]], lab[tri[:, 1]]), lab[tri[:, 2]])
        new = lab.copy()
        for k in range(3):
            np.minimum.at(new, tri[:, k], m)
        new = new[new]
        if (new == lab).all():
            break
        lab = new
    _, tl = np.unique(lab[tri[:, 0]], return_inverse=True)
    return tl.reshape(-1)


def thin_out(pos, nrm, uv, idx, keep, grow, seed):
    """Keep a share of the separate pieces (leaves, fronds) and enlarge the survivors about their roots."""
    lab = islands(pos, idx)
    n = lab.max() + 1
    rng = np.random.default_rng(seed)
    # the biggest pieces are the stems: always kept
    area = np.linalg.norm(np.cross(pos[idx[:, 1]] - pos[idx[:, 0]], pos[idx[:, 2]] - pos[idx[:, 0]]), axis=1)
    ia = np.zeros(n)
    np.add.at(ia, lab, area)
    chosen = rng.random(n) < keep
    if n < 6:
        chosen[:] = True
    sel = chosen[lab]
    pos = pos.copy()
    if grow != 1.0:
        vlab = np.zeros(len(pos), dtype=np.int64)
        vlab[idx.reshape(-1)] = np.repeat(lab, 3)
        # root of a piece: its lowest point
        low = np.full(n, 1e9)
        np.minimum.at(low, vlab, pos[:, 1])
        root = np.zeros((n, 3))
        cnt = np.zeros(n)
        near = pos[:, 1] <= low[vlab] + 0.01
        np.add.at(root, vlab[near], pos[near])
        np.add.at(cnt, vlab[near], 1)
        root /= np.maximum(cnt, 1)[:, None]
        pos = root[vlab] + (pos - root[vlab]) * grow
    return compact(pos, nrm, uv, idx[sel])


# ---------------------------------------------------------------- textures
def fill_transparent(rgb, a):
    """Spread colour into the transparent texels so that filtering never drags in a foreign fringe."""
    rgb = rgb.astype(np.float64) * (a[..., None] > 0.02)
    w = (a > 0.02).astype(np.float64)
    levels = [(rgb, w)]
    while levels[-1][0].shape[0] > 1:
        c, ww = levels[-1]
        h = c.shape[0] // 2
        c2 = c.reshape(h, 2, h, 2, 3).sum(axis=(1, 3))
        w2 = ww.reshape(h, 2, h, 2).sum(axis=(1, 3))
        nz = w2 > 0
        c2[nz] /= w2[nz][:, None]
        levels.append((c2, nz.astype(np.float64)))
    out = levels[-1][0]
    for c, ww in reversed(levels[:-1]):
        up = np.repeat(np.repeat(out, 2, axis=0), 2, axis=1)
        out = np.where(ww[..., None] > 0, c, up)
    return out


def load_maps(model_dir, mat, tint, size):
    """Colour, packed normal + roughness, and occlusion of a material, as float arrays `size` across."""
    def img(rel, mode):
        return Image.open(os.path.join(model_dir, rel)).convert(mode).resize((size, size), Image.LANCZOS)
    col = np.clip(np.asarray(img(mat["color"], "RGB"), dtype=np.float64) * np.array(tint), 0, 255)
    nor = np.asarray(img(mat["normal"], "RGB"), dtype=np.float64) if mat["normal"] else np.full((size, size, 3), 127.5)
    arm = np.asarray(img(mat["arm"], "RGB"), dtype=np.float64) if mat["arm"] else np.full((size, size, 3), 200.0)
    rough_only = mat["arm"] and "_rough_" in mat["arm"]
    rough = arm[..., 0] if rough_only else arm[..., 1]
    ao = np.full((size, size), 255.0) if rough_only else arm[..., 0]
    return col, np.dstack([nor[..., 0], 255.0 - nor[..., 1], rough]), ao


def write_textures(mname, model_dir, mat, alpha_path, tint=(1.0, 1.0, 1.0)):
    col, n, ao = load_maps(model_dir, mat, tint, TEX)
    if mat["cutout"]:
        src = Image.open(os.path.join(model_dir, mat["color"]))
        if alpha_path and os.path.exists(alpha_path):
            a = np.asarray(Image.open(alpha_path).convert("L").resize((TEX, TEX), Image.LANCZOS), dtype=np.float64) / 255.0
        elif src.mode == "RGBA":
            a = np.asarray(src.getchannel("A").resize((TEX, TEX), Image.LANCZOS), dtype=np.float64) / 255.0
        else:
            raise SystemExit(f"{mname}: cut-out material without coverage")
        col = fill_transparent(col, a)
        rgba = np.dstack([col, a * 255.0]).round().astype(np.uint8)
        Image.fromarray(rgba, "RGBA").save(f"{OUT}/{mname}_a.png", optimize=True)
    else:
        Image.fromarray(col.round().astype(np.uint8), "RGB").save(f"{OUT}/{mname}_a.jpg", quality=92)
    Image.fromarray(n.round().astype(np.uint8), "RGB").save(f"{OUT}/{mname}_n.jpg", quality=92)
    Image.fromarray(ao.round().astype(np.uint8), "L").save(f"{OUT}/{mname}_h.jpg", quality=88)


# Small props share a texture: four of them to a sheet, a quarter each.
ATLAS = []  # sheets: lists of up to four (key, model_dir, mat, tint)


def atlas_place(key, model_dir, mat, tint):
    for si, sheet in enumerate(ATLAS):
        for qi, e in enumerate(sheet):
            if e[0] == key:
                return si, qi
    if not ATLAS or len(ATLAS[-1]) == 4:
        ATLAS.append([])
    ATLAS[-1].append((key, model_dir, mat, tint))
    return len(ATLAS) - 1, len(ATLAS[-1]) - 1


def write_atlases():
    h = TEX // 2
    for si, sheet in enumerate(ATLAS):
        col = np.full((TEX, TEX, 3), 110.0)
        nrm = np.zeros((TEX, TEX, 3)) + np.array([127.5, 127.5, 200.0])
        ao = np.full((TEX, TEX), 255.0)
        for qi, (_, mdir, mat, tint) in enumerate(sheet):
            c, n, a = load_maps(mdir, mat, tint, h)
            y, x = (qi // 2) * h, (qi % 2) * h
            col[y:y + h, x:x + h], nrm[y:y + h, x:x + h], ao[y:y + h, x:x + h] = c, n, a
        Image.fromarray(col.round().astype(np.uint8), "RGB").save(f"{OUT}/sheet_{si + 1}_a.jpg", quality=92)
        Image.fromarray(nrm.round().astype(np.uint8), "RGB").save(f"{OUT}/sheet_{si + 1}_n.jpg", quality=92)
        Image.fromarray(ao.round().astype(np.uint8), "L").save(f"{OUT}/sheet_{si + 1}_h.jpg", quality=88)


# ---------------------------------------------------------------- output
def oct_encode(n):
    n = n / np.maximum(np.abs(n).sum(axis=1, keepdims=True), 1e-9)
    x, y = n[:, 0].copy(), n[:, 2].copy()
    neg = n[:, 1] < 0
    ox = (1 - np.abs(y)) * np.where(x >= 0, 1, -1)
    oy = (1 - np.abs(x)) * np.where(y >= 0, 1, -1)
    x[neg], y[neg] = ox[neg], oy[neg]
    return np.c_[np.round((x * 0.5 + 0.5) * 255), np.round((y * 0.5 + 0.5) * 255)].astype(np.uint8)


def pack_part(mat_slot, kind, pos, nrm, uv, idx, ao, wind):
    lo, hi = pos.min(0), pos.max(0)
    size = np.maximum(hi - lo, 1e-6)
    ulo, uhi = uv.min(0), uv.max(0)
    usize = np.maximum(uhi - ulo, 1e-6)
    v = np.zeros(len(pos), dtype=[("p", "<u2", 3), ("n", "u1", 2), ("uv", "<u2", 2), ("ao", "u1"), ("w", "u1")])
    v["p"] = np.round((pos - lo) / size * 65535)
    v["n"] = oct_encode(nrm)
    v["uv"] = np.round((uv - ulo) / usize * 65535)
    v["ao"] = np.clip(np.round(ao * 255), 0, 255)
    v["w"] = np.clip(np.round(wind * 255), 0, 255)
    head = struct.pack("<BBHII", mat_slot, kind, 0, len(pos), idx.size) + struct.pack("<6f", *lo, *size) + struct.pack("<4f", *ulo, *usize)
    return head + v.tobytes() + idx.astype("<u4").tobytes()


MATS = []  # (name, cutout)
MESHES = []  # name


def mat_slot(name, cutout):
    for i, m in enumerate(MATS):
        if m[0] == name:
            return i
    MATS.append((name, cutout))
    return len(MATS) - 1


def norm_rock(pos):
    lo, hi = pos.min(0), pos.max(0)
    return (pos - (lo + hi) * 0.5) / ((hi - lo) * 0.5) * 0.94


def norm_log(pos):
    lo, hi = pos.min(0), pos.max(0)
    c = (lo + hi) * 0.5
    p = pos - c
    p[:, 0] /= hi[0] - lo[0]
    # the trunk's own thickness, not that of a stray branch stub
    r = np.percentile(np.hypot(p[:, 1], p[:, 2]), 80)
    p[:, 1:] /= r
    return p


def norm_ground(pos, scale=1.0):
    lo, hi = pos.min(0), pos.max(0)
    low = pos[pos[:, 1] < lo[1] + 0.25 * (hi[1] - lo[1])]
    c = np.array([low[:, 0].mean(), 0.0, low[:, 2].mean()])
    return (pos - c) * scale


def norm_flat(pos, scale=1.0):
    lo, hi = pos.min(0), pos.max(0)
    c = np.array([(lo[0] + hi[0]) * 0.5, lo[1], (lo[2] + hi[2]) * 0.5])
    return (pos - c) * scale


def norm_centre(pos):
    # loose things turn about their middle once the truck has knocked them over
    return pos - (pos.min(0) + pos.max(0)) * 0.5


def norm_stump(pos):
    # origin on the axis of the stem, at ground level (where the model's own origin plane is)
    hi = pos[:, 1].max()
    top = pos[pos[:, 1] > hi - 0.12]
    return pos - np.array([top[:, 0].mean(), 0.0, top[:, 2].mean()])


def export(name, model, nodes, kind, tris, scale=1.0, tint=(1.0, 1.0, 1.0), stiff=1.0, sheet=False):
    """kind: rock | log | stump | flat | plant. tris: triangle budget of the nearest level."""
    mdir = f"{SRC}/models/{model}"
    prims, mats = MODELS.setdefault(model, load_gltf(f"{mdir}/{model}.gltf"))
    def want(node):
        return nodes is None or any(node.startswith(s[1:]) if s.startswith("^") else (node.endswith(s) or node.endswith(s + "_LOD0")) for s in nodes)
    # panes of glass are left out: the game has its own glass
    sel = [p for p in prims if want(p["node"]) and not (mats[p["mat"]]["name"] or "").endswith("_glass")]
    if not sel:
        raise SystemExit(f"{name}: no nodes {nodes} in {model}: {sorted(set(p['node'] for p in prims))}")
    allpos = np.concatenate([p["pos"] for p in sel])
    fn = {"rock": norm_rock, "log": norm_log, "stump": norm_stump, "flat": lambda p: norm_flat(p, scale), "prop": norm_centre, "plant": lambda p: norm_ground(p, scale)}[kind]
    xf = fn(allpos.copy())
    lods = [[], [], []]
    off = 0
    total = sum(len(p["idx"]) for p in sel)
    for p in sel:
        pos = xf[off:off + len(p["pos"])]
        off += len(p["pos"])
        m = mats[p["mat"]]
        mname = f"{model}{'' if len(mats) == 1 else '_' + m['name'].replace(model + '_', '')}"
        uv_in = p["uv"]
        if sheet and not m["cutout"]:
            si, qi = atlas_place(mname, mdir, m, tint)
            slot = mat_slot(f"sheet_{si + 1}", False)
            # into its quarter of the sheet, a little in from the edges
            uv_in = (np.mod(uv_in, 1.0) * 0.488 + 0.006) + np.array([(qi % 2) * 0.5, (qi // 2) * 0.5])
            p = dict(p, uv=uv_in)
            mname = None
        else:
            slot = mat_slot(mname, m["cutout"])
        if mname and (not os.path.exists(f"{OUT}/{mname}_n.jpg") or mname not in DONE_TEX):
            alpha = None
            for cand in (f"{mdir}/alpha/{m['name']}_alpha_2k.png", f"{mdir}/alpha/{model}_alpha_2k.png"):
                if os.path.exists(cand):
                    alpha = cand
            write_textures(mname, mdir, m, alpha, tint)
            DONE_TEX.add(mname)
        share = len(p["idx"]) / total
        if m["cutout"]:
            h = max(xf[:, 1].max(), 1e-3)
            for li, (keep, grow) in enumerate([(1.0, 1.0), (0.42, 1.45), (0.16, 2.2)]):
                q, n, u, i = thin_out(pos, p["nrm"], p["uv"], p["idx"], keep, grow, 7 + li) if li else compact(pos, p["nrm"], p["uv"], p["idx"])
                if len(i) == 0:
                    continue
                hf = np.clip(q[:, 1] / h, 0, 1)
                lods[li].append(pack_part(slot, 1, q, n, u, i, 0.45 + 0.55 * hf, np.clip(hf ** 1.4 * stiff, 0, 1)))
        else:
            for li, t in enumerate([tris, tris / 5, tris / 22]):
                q, n, u, i = decimate(pos, p["uv"], p["idx"], max(60, t * share))
                # a lamp's bulb is its own kind of part: it glows after dark
                lods[li].append(pack_part(slot, 2 if (m["name"] or "").endswith("_bulb") else 0, q, n, u, i, np.ones(len(q)), np.zeros(len(q))))
    blob = b"TM01" + struct.pack("<I", 3)
    for parts in lods:
        blob += struct.pack("<I", len(parts)) + b"".join(parts)
    open(f"{OUT}/{name}.tm", "wb").write(blob)
    lo, hi = xf.min(0), xf.max(0)
    MESHES.append((name, (hi - lo) * 0.5))
    print(f"{name:14s} {total:7d} tris -> {len(blob) // 1024:5d} KiB  size {np.round(hi - lo, 2)}")


MODELS = {}
DONE_TEX = set()

# ---- stones: unit lumps, the game scales them to the size its collision shape wants
for k in range(1, 7):
    export(f"rock_{k}", "rock_moss_set_01", [f"rock0{k}"], "rock", 5000)
for k in range(7, 14):
    export(f"rock_{k}", "rock_moss_set_02", [f"rock{k:02d}"], "rock", 5000)
export("rock_14", "boulder_01", None, "rock", 9000)
export("rock_15", "stone_01", None, "rock", 6000)
export("rock_16", "rock_07", None, "rock", 6000)
# ---- dead wood
export("stump_1", "tree_stump_01", None, "stump", 12000)
export("stump_2", "tree_stump_02", None, "stump", 12000)
export("log_1", "dead_tree_trunk", None, "log", 14000)
export("log_2", "dead_tree_trunk_02", None, "log", 14000)
for k, s in enumerate("abc"):
    export(f"branch_{k + 1}", "dry_branches_medium_01", [f"_{s}"], "flat", 3500)
for k, s in enumerate("ab"):
    export(f"roots_{k + 1}", "pine_roots", [f"_{s}"], "flat", 9000)
# ---- plants
for k, s in enumerate("abcd"):
    export(f"fern_{k + 1}", "fern_02", [f"_{s}"], "plant", 0, stiff=0.8)
for k, s in enumerate("abcd"):
    export(f"shrub_{k + 1}", "shrub_02", [f"_{s}"], "plant", 0, stiff=0.6)

# ---- what people leave about: a village street, a yard, a depot (sizes as modelled, feet on the ground)
for k in range(1, 4):
    export(f"pole_{k}", "modular_electricity_poles", [f"^preset_0{k}_"], "prop", 7000, sheet=True)
export("lamp_post", "street_lamp_01", None, "prop", 9000)
export("lamp_arm", "street_lamp_02", None, "prop", 6000, sheet=True)
export("barrier_1", "concrete_road_barrier", None, "prop", 5000)
export("barrier_2", "concrete_road_barrier_02", None, "prop", 5000, sheet=True)
export("car_tarp", "covered_car", None, "prop", 12600)
export("compressor", "old_military_compressor", None, "prop", 12000)
export("picnic", "wooden_picnic_table", None, "prop", 8000, sheet=True)
for name, model, nodes, tris in [
    ("tyre", "old_tyre", None, 2900), ("rim", "rusted_wheel_rim_01", None, 5000), ("barrel_a", "Barrel_01", None, 2700), ("barrel_b", "Barrel_02", None, 2700),
    ("barrel_c", "barrel_03", None, 1500), ("stove", "barrel_stove", None, 6000), ("trashcan", "metal_trash_can", ["metal_trash_can_rust", "metal_trash_can_rust_handle_left", "metal_trash_can_rust_handle_right"], 5400),
    ("crate_mil", "old_military_crate", None, 5000), ("crate_1", "wooden_crate_01", None, 5000), ("crate_2", "wooden_crate_02", None, 5000),
    ("propane", "propane_tank", None, 5000), ("jerrycan", "metal_jerrycan", None, 6000), ("generator", "portable_generator", None, 9000),
    ("handtruck", "hand_truck", None, 6000), ("powerbox", "power_box_01", None, 6000), ("ubox_1", "utility_box_01", None, 4400), ("ubox_2", "utility_box_02", None, 6000),
    ("manhole", "water_manhole_cover", None, 3000), ("cement", "cement_bag", None, 850), ("ladder", "wooden_ladder", None, 5000), ("trashbag", "trashbag", None, 4500),
    ("bench", "painted_wooden_bench", None, 630), ("bucket", "wooden_bucket_01", None, 5000), ("wcan", "watering_can_metal_01", None, 6000),
]:
    export(name, model, nodes, "prop", tris, sheet=True)
write_atlases()

# ---- the table the game reads
with open(f"{ROOT}/src/scan_gen.rs", "w") as f:
    f.write("//! Generated by tools/import_scans.py: the scanned models and their materials. Do not edit.\n\n")
    f.write("/// (name, cut-out, colour, normal + roughness, occlusion)\n")
    f.write("pub const MATS: &[(&str, bool, &[u8], &[u8], &[u8])] = &[\n")
    for name, cut in MATS:
        ext = "png" if cut else "jpg"
        f.write(f'    ("{name}", {str(cut).lower()}, include_bytes!("../assets/scans/{name}_a.{ext}"), include_bytes!("../assets/scans/{name}_n.jpg"), include_bytes!("../assets/scans/{name}_h.jpg")),\n')
    f.write("];\n\n/// (name, mesh, half extents of the nearest level)\npub const MESHES: &[(&str, &[u8], [f32; 3])] = &[\n")
    for name, h in MESHES:
        f.write(f'    ("{name}", include_bytes!("../assets/scans/{name}.tm"), [{h[0]:.3f}, {h[1]:.3f}, {h[2]:.3f}]),\n')
    f.write("];\n")
print(len(MATS), "materials,", len(MESHES), "meshes")

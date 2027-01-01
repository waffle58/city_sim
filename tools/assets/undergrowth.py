"""Undergrowth cards and plant meshes: sword fern, salal, grass clumps; plus textures for the scanned props.

usage: undergrowth.py <downloads dir> <BACKUP/resourcetemp/textures dir> <output dir> <poly haven dir>
Writes undergrowth_albedo.raw / undergrowth_normal.raw and <plant>_lod<n>.bin into <output dir>.
Lengths are metres. The scanned props are simplified by godot/dev/bake/bake_scans.gd.
"""
import os
import sys

import cv2
import numpy as np

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
import boughs
import mips
import trees

SIDE = 1024
LAYER = {"fern": 0, "salal": 1, "grass": 2, "driftwood": 3, "log": 4, "boulder": 5, "stump": 6}
models = sys.argv[4]
boughs.CELL = SIDE // 2


def finished(cards):
    """Joins four cards, bleeding colour outwards."""
    rgba, normal = np.zeros((SIDE, SIDE, 4), np.float32), np.zeros((SIDE, SIDE, 3), np.float32)
    half = SIDE // 2
    for i, card in enumerate(cards):
        r = np.s_[i // 2 * half:(i // 2 + 1) * half, i % 2 * half:(i % 2 + 1) * half]
        weight = card.a[..., None]
        color, have = card.rgb.copy(), weight.copy()
        for sigma in (1.5, 5, 20, 90):
            w = cv2.GaussianBlur(card.a, (0, 0), sigma)[..., None]
            take = (1 - have) * np.clip(w * 30, 0, 1)
            color += take * cv2.GaussianBlur(card.rgb, (0, 0), sigma) / np.maximum(w, 1e-4)
            have += take
        alpha = card.a.copy()
        alpha[:2], alpha[:, :2], alpha[:, -2:] = 0, 0, 0
        rgba[r] = np.dstack([color, alpha])
        n = card.n / np.maximum(weight, 0.05)
        normal[r] = np.dstack([np.zeros_like(alpha), n[..., 1] * 0.5 + 0.5, n[..., 0] * 0.5 + 0.5])
    return rgba.clip(0, 1)[..., [2, 1, 0, 3]], np.dstack([normal.clip(0, 1)[..., ::-1], np.ones((SIDE, SIDE), np.float32)])


def salal_card(seed, leaves):
    card = boughs.Card(seed)
    rng, cell = card.rng, boughs.CELL
    axis, heading = boughs.curve((cell / 2, cell - 2), rng.normal(0, 0.15), cell * 0.8, rng.normal(0, 0.5), 16, rng, 0.09)
    stems = [(axis, heading, 5)]
    for j in (4, 7, 10):
        side = rng.choice([-1, 1])
        pts, ang = boughs.curve(axis[j], heading[j] + side * rng.uniform(0.5, 0.9), cell * rng.uniform(0.3, 0.45), -side * 0.4, 9, rng, 0.08)
        stems.append((pts, ang, 3))
    for pts, _, w in stems:
        card.stem(pts, w, 1.5, (0.10, 0.13, 0.22))
    for light in (0.5, 0.75, 1.0):
        for pts, ang, _ in stems:
            for k in range(1, len(pts)):
                side = 1 if (k + int(light * 4)) % 2 else -1
                leaf = boughs.shrink(leaves[rng.integers(len(leaves))], rng.uniform(70, 100))
                card.paste(leaf, pts[k] + rng.normal(0, 3, 2), ang[k] + side * rng.uniform(0.4, 1.3),
                           np.array([0.60, 0.50, 0.46]) * light * rng.uniform(0.85, 1.15), rng.normal(0, 0.35, 2))
    return card


def grass_card(seed, blades, count, height, tint):
    card = boughs.Card(seed)
    rng, cell = card.rng, boughs.CELL
    for k in range(count):
        depth = k / count
        x = cell * (0.5 + rng.normal(0, 0.12))
        blade = boughs.shrink(blades[rng.integers(len(blades))], cell * height * rng.uniform(0.45, 1.0))
        wide = (max(5, int(blade.shape[1] * 1.5)), blade.shape[0])
        blade = boughs.split(lambda i: cv2.resize(i, wide, interpolation=cv2.INTER_LINEAR), blade)
        fade = np.linspace(1.1, 0.35, blade.shape[0])[:, None, None] ** 0.8
        blade = blade.copy()
        blade[..., :3] *= fade
        card.paste(blade, (x, cell - 1), rng.normal(0, 0.28) + (x / cell - 0.5) * 1.6,
                   np.array(tint) * (0.6 + 0.4 * depth) * rng.uniform(0.85, 1.15), rng.normal(0, 0.3, 2), rng.random() < 0.5)
    return card


def textures():
    albedo, normal = {}, {}
    scans = sys.argv[2]
    leaf = [boughs.read(f"{sys.argv[1]}/LeafSet022/LeafSet022_2K-JPG_{n}.jpg", f) for n, f in (("Color", 1), ("Opacity", 0), ("NormalGL", 1))]
    leaves = [boughs.shrink(boughs.cut(*leaf, b), 150) for b in ((350, 560, 20, 490), (700, 920, 20, 490), (390, 620, 520, 990), (690, 930, 510, 990))]
    albedo["salal"], normal["salal"] = finished([salal_card(s, leaves) for s in (1, 2, 3, 4)])

    color, alpha = boughs.read(f"{scans}/grass_medium_02_diff_4k.jpg"), boughs.read(f"{scans}/grass_medium_02_alpha_4k.png", 0)
    dry = boughs.read(f"{scans}/grass_medium_02_dry_diff_4k.png")
    flat = np.full_like(color, 0.5)
    boxes = ((10, 155, 15, 965), (115, 310, 165, 970), (330, 390, 230, 730), (640, 840, 170, 890), (850, 960, 20, 995))
    green = [boughs.shrink(boughs.cut(color, alpha, flat, b), 420) for b in boxes]
    straw = [boughs.shrink(boughs.cut(dry, alpha, flat, b), 420) for b in boxes]
    for blade in straw:
        grey = blade[..., :3].mean(-1, keepdims=True)
        blade[..., :3] = grey + (blade[..., :3] - grey) * 0.55
    mixed = green * 4 + straw
    albedo["grass"], normal["grass"] = finished([
        grass_card(11, mixed, 75, 0.62, (0.62, 0.86, 0.66)), grass_card(12, mixed, 80, 0.97, (0.60, 0.84, 0.68)),
        grass_card(13, straw, 75, 0.95, (0.66, 0.88, 0.94)), grass_card(14, straw + green, 75, 0.7, (0.62, 0.84, 0.80))])

    def scanned(name, asset, alpha=None):
        base = f"{models}/{asset}/textures/{asset}_"
        albedo[name] = mips.load(base + "diff_1k.jpg")
        if alpha:
            albedo[name][..., 3] = cv2.imread(f"{models}/{asset}/{alpha}", 0) / 255.0
        normal[name] = mips.load(base + "nor_gl_1k.jpg")
    scanned("fern", "fern_02", "alpha.png")
    scanned("driftwood", "dead_tree_trunk_02")
    scanned("log", "dead_tree_trunk")
    scanned("boulder", "rock_moss_set_02")
    scanned("stump", "tree_stump_01")
    # Driftwood is bleached silver by salt and sun.
    wood = albedo["driftwood"]
    grey = wood[..., :3].mean(-1, keepdims=True)
    wood[..., :3] = np.clip((grey + (wood[..., :3] - grey) * 0.3) * 0.75 + 0.22, 0, 1)
    fern = albedo["fern"]
    fern[..., :3] *= np.array([0.62, 0.84, 0.72])

    tiles = {"fern": (1, 1), "salal": (2, 2), "grass": (2, 2)}
    cache = sys.argv[3]
    mips.write(f"{cache}/undergrowth_albedo.raw", SIDE, SIDE, [mips.chain(albedo[n], True, tiles.get(n)) for n in LAYER])
    mips.write(f"{cache}/undergrowth_normal.raw", SIDE, SIDE, [mips.chain(normal[n], False) for n in LAYER])


def strip(mesh, start, azimuth, pitch, bend, length, width, segments, box, layer, roof, phase, sink=0.0):
    """An arching leaf strip; box is (u0, u1, v base, v tip)."""
    u = np.linspace(0, 1, segments + 1)
    d = trees.frame(azimuth, pitch + bend * u)
    spine = np.vstack([start, start + np.cumsum((d[1:] + d[:-1]) / 2 * length / segments, 0)])
    spine[:, 1] -= sink
    side = trees.unit(np.cross(d, trees.UP))
    up = np.cross(side, d)
    lanes = np.array([-1.0, 0.0, 1.0]) if roof else np.array([-1.0, 1.0])
    p = spine[:, None] + side[:, None] * (lanes * width / 2)[None, :, None] - up[:, None] * (np.abs(lanes) * roof * width / 2)[None, :, None]
    out = p * np.array([1, 0, 1]) * 1.2 + np.array([0, 0.5, 0])
    n = trees.unit(up[:, None] * 0.5 + trees.unit(out))
    ao = np.clip(0.3 + 0.9 * np.linalg.norm(p - start * 0.5, axis=-1) / length, 0, 1)
    c = np.stack([ao, np.broadcast_to(u[:, None] * 0.5, ao.shape), np.full_like(ao, phase), np.ones_like(ao)], -1)
    uv = np.stack(np.broadcast_arrays(box[0] + (lanes * 0.5 + 0.5)[None] * (box[1] - box[0]), (box[2] + (box[3] - box[2]) * u)[:, None]), -1)
    mesh.grid(p, n, side[:, None], c, uv, layer, 1.0)


def fern(seed, lod):
    rng, mesh = np.random.default_rng(seed), trees.Mesh()
    boxes = [(0.09, 0.27, 0.95, 0.10), (0.34, 0.45, 0.76, 0.02), (0.72, 0.85, 0.87, 0.10)]
    count = 17 if lod == 0 else 8
    for k in range(count):
        inner = k % 3 == 0
        strip(mesh, np.array([0, 0.02, 0.0]), k * 2.39996 + rng.normal(0, 0.2), 1.25 if inner else rng.uniform(0.75, 1.0), -rng.uniform(1.1, 1.7),
              rng.uniform(0.75, 1.05), (0.19 if lod == 0 else 0.27), 4 if lod == 0 else 2, boxes[k % 3], LAYER["fern"], 0.25 if lod == 0 else 0, rng.random())
    return mesh


def salal(seed, lod):
    rng, mesh = np.random.default_rng(seed), trees.Mesh()
    for k in range(18 if lod == 0 else 8):
        a = k * 2.39996
        cell = rng.integers(4)
        x, y = cell % 2 * 0.5, cell // 2 * 0.5
        start = np.array([np.cos(a), 0, np.sin(a)]) * rng.uniform(0, 0.35)
        strip(mesh, start, a + rng.normal(0, 0.5), rng.uniform(0.7, 1.45), -rng.uniform(0.3, 0.9), rng.uniform(0.75, 1.15), rng.uniform(0.65, 0.9) * (1 if lod == 0 else 1.25),
              2 if lod == 0 else 1, (x + 0.02, x + 0.48, y + 0.499, y + 0.02), LAYER["salal"], 0.3 if lod == 0 else 0, rng.random())
    return mesh


def grass(seed, lod, cells, height):
    rng, mesh = np.random.default_rng(seed), trees.Mesh()
    for k in range(5 if lod == 0 else 2):
        cell = cells[k % len(cells)]
        x, y = cell % 2 * 0.5, cell // 2 * 0.5
        a = k * np.pi * (0.382 if lod == 0 else 0.5) + rng.normal(0, 0.1)
        offset = np.array([np.cos(a + 1.57), 0, np.sin(a + 1.57)]) * rng.uniform(-0.1, 0.1)
        strip(mesh, offset, a, 1.5, -0.35 if lod == 0 else -0.1, height * rng.uniform(0.85, 1.1), height * 1.05, 2 if lod == 0 else 1,
              (x + 0.01, x + 0.49, y + 0.498, y + 0.01), LAYER["grass"], 0, rng.random())
    # Grass lights like the ground it grows from.
    for part in mesh.parts:
        part[:, 3:6] = trees.unit(part[:, 3:6] * 0.35 + trees.UP)
        part[:, 10] = np.clip(0.45 + part[:, 1] / height, 0, 1)
    return mesh


if __name__ == "__main__":
    textures()
    for lod in (0, 1):
        for name, mesh in {"fern_a": fern(1, lod), "fern_b": fern(2, lod), "salal_a": salal(3, lod), "salal_b": salal(4, lod),
                           "grass_short": grass(5, lod, (0, 3), 0.38), "grass_tall": grass(6, lod, (1, 1, 0), 0.75), "grass_dry": grass(7, lod, (2, 2, 3), 0.7)}.items():
            v, triangles = mesh.save(f"{sys.argv[3]}/under/{name}_lod{lod}.bin", 1.0)
            print(name, lod, triangles, "%.2f m" % v[:, 1].max())

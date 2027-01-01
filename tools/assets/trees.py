"""Grows the tree meshes (two levels of detail per individual) from the bough cards made by boughs.py.

usage: trees.py <output dir>
Writes <name>_lod<n>.bin for godot/dev/bake/bake_meshes.gd, and the table of trees to
godot/assets/vegetation/tree_table.gd.
Binary layout: u32 vertices, u32 indices, then f32 position[3] normal[3] tangent[4] colour[4] uv[2] uv2[2]
per vertex and u32 indices. All lengths are fractions of the tree height.

Vertex colour: R crown ambient occlusion, G wind weight, B branch phase. UV2: texture layer, foliage flag.
"""
import os
import sys

import numpy as np

LAYER = {n: i for i, n in enumerate(["spruce", "hemlock", "douglas", "alder", "young", "dead",
                                     "bark_spruce", "bark_hemlock", "bark_douglas", "bark_alder", "bark_snag"])}
UP = np.array([0.0, 1.0, 0.0])


def unit(v):
    return v / np.maximum(np.linalg.norm(v, axis=-1, keepdims=True), 1e-9)


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


class Mesh:
    def __init__(self):
        self.parts, self.shapes, self.indices, self.count = [], [], [], 0

    def grid(self, position, normal, tangent, color, uv, layer, foliage):
        """Adds a (rows, columns) patch of vertices."""
        rows, cols = position.shape[:2]
        n = rows * cols
        t4 = np.concatenate([np.broadcast_to(tangent, position.shape), np.ones((rows, cols, 1))], -1)
        uv2 = np.broadcast_to([layer, foliage], (rows, cols, 2))
        self.shapes.append((rows, cols))
        self.parts.append(np.concatenate([position, normal, t4, color, uv, uv2], -1).reshape(n, -1))
        i = (np.arange(rows - 1)[:, None] * cols + np.arange(cols - 1)[None]).ravel() + self.count
        self.indices.append(np.stack([i, i + 1, i + cols, i + 1, i + cols + 1, i + cols], -1).ravel())
        self.count += n

    def tube(self, points, radii, sides, layer, tile, phase=0.0, sway=0.0, ao=0.8):
        points, radii = np.asarray(points, float), np.asarray(radii, float)
        along = unit(np.gradient(points, axis=0))
        side = unit(np.cross(along, [0.31, 0.17, 0.93]))
        other = np.cross(along, side)
        a = np.linspace(0, 2 * np.pi, sides + 1)
        n = side[:, None] * np.cos(a)[None, :, None] + other[:, None] * np.sin(a)[None, :, None]
        t = -side[:, None] * np.sin(a)[None, :, None] + other[:, None] * np.cos(a)[None, :, None]
        p = points[:, None] + n * radii[:, None, None]
        dist = np.r_[0, np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))]
        wraps = max(1, round(2 * np.pi * radii.max() / tile))
        uv = np.stack(np.broadcast_arrays(a[None] / (2 * np.pi) * wraps, -dist[:, None] / tile), -1)
        level = np.broadcast_to(np.asarray(ao, float), (len(points),))
        c = np.stack(np.broadcast_arrays(level[:, None], sway * np.linspace(0, 1, len(points))[:, None], phase, 0.0, a[None]), -1)[..., :4]
        self.grid(p, n, t, c, uv, layer, 0.0)

    def save(self, path, scale):
        v = np.concatenate(self.parts).astype("<f4")
        v[:, :3] *= scale
        i = np.concatenate(self.indices).astype("<u4")
        with open(path, "wb") as f:
            np.array([len(v), len(i)], "<u4").tofile(f)
            v.tofile(f)
            i.tofile(f)
        return v, len(i) // 3


class Foliage:
    """Leaf area on a coarse grid, for the share of sky seen from any point in the crown."""
    CELL = 0.02
    SHAPE = np.array([50, 56, 50])

    def __init__(self, mesh):
        self.grid = np.zeros(self.SHAPE)
        for part, (rows, cols) in zip(mesh.parts, mesh.shapes):
            if part[0, 17] < 0.5 or part[0, 16] == LAYER["dead"]:
                continue
            p = part[:, :3].reshape(rows, cols, 3)
            a, b, c, d = p[:-1, :-1], p[:-1, 1:], p[1:, :-1], p[1:, 1:]
            area = np.linalg.norm(np.cross(b - c, d - a), axis=-1) / 2
            for u in np.linspace(0.1, 0.9, 5):
                for v in np.linspace(0.1, 0.9, 5):
                    at = (a * (1 - v) + b * v) * (1 - u) + (c * (1 - v) + d * v) * u
                    np.add.at(self.grid, tuple(self.index(at).reshape(-1, 3).T), (area / 25 * 0.5).ravel())
        self.grid /= self.CELL ** 3
        k = np.arange(24)
        elevation = np.arcsin(0.2 + 0.78 * (k + 0.5) / 24)
        self.rays = frame(k * 2.39996, elevation)

    def index(self, p):
        i = np.floor(p / self.CELL + [self.SHAPE[0] / 2, 0, self.SHAPE[2] / 2]).astype(int)
        return np.clip(i, 0, self.SHAPE - 1)

    def openness(self, p):
        total = np.zeros(len(p))
        for ray in self.rays:
            depth = np.zeros(len(p))
            for s in np.arange(0.03, 0.5, self.CELL):
                i = self.index(p + ray * s)
                depth += self.grid[i[:, 0], i[:, 1], i[:, 2]]
            total += np.exp(-0.5 * self.CELL * depth)
        return total / len(self.rays)

    def apply(self, mesh, reference):
        """Replaces the rough occlusion of foliage vertices with the measured one. Returns the normaliser."""
        leaves = [p for p in mesh.parts if p[0, 17] > 0.5]
        if not leaves:
            return 1.0
        seen = [self.openness(p[:, :3]) for p in leaves]
        reference = reference or float(np.quantile(np.concatenate(seen), 0.93))
        for part, v in zip(leaves, seen):
            part[:, 10] = np.clip(v / reference, 0, 1) ** 0.8
        return reference


class Crown:
    """Shape of the crown, used for branch lengths, bent normals and occlusion."""

    def __init__(self, base, radius, profile, center=0.35):
        self.base, self.radius, self.profile, self.center = base, radius, profile, center

    def relative(self, y):
        return (y - self.base) / (1 - self.base)

    def reach(self, y):
        return self.radius * np.maximum(self.profile(np.clip(self.relative(y), 0, 1)), 0.03)

    def shade(self, p, floor=0.3):
        """Ambient occlusion and outward normal for points inside the crown."""
        r = np.linalg.norm(p[..., [0, 2]], axis=-1)
        reach = self.reach(p[..., 1])
        depth = np.clip(r / np.maximum(reach, 0.01), 0, 1.15)
        height = self.relative(p[..., 1])
        ao = floor + (1 - floor) * smooth(0.1, 0.95, depth) * (0.62 + 0.38 * smooth(0.0, 0.7, height))
        ao = np.maximum(ao, smooth(0.9, 1.0, height) * 0.95)
        out = np.stack([p[..., 0], np.zeros_like(r), p[..., 2]], -1) / np.maximum(reach, 0.01)[..., None]
        out[..., 1] = 0.35 + 0.9 * np.clip(height - self.center + 0.15, -0.35, 1)
        return ao, unit(out)


def frame(azimuth, pitch):
    flat = np.stack([np.cos(azimuth) * np.ones_like(pitch), np.zeros_like(pitch), np.sin(azimuth) * np.ones_like(pitch)], -1)
    return flat * np.cos(pitch)[..., None] + UP * np.sin(pitch)[..., None]


def bough(mesh, crown, b, segments, across, curtain, widen, foliage_layer):
    """A drooping roof-shaped card following a curved spine, with an optional hanging curtain under it."""
    if curtain:
        # Live boughs begin on the far side of the stem, which hides the pole behind foliage.
        b = dict(b, start=b["start"] - frame(b["azimuth"], np.array(b["pitch"])) * b["length"] * 0.14, length=b["length"] * 1.14)
    u = np.linspace(0, 1, segments + 1)
    fine = np.linspace(0, 1, 13)
    pitch = b["pitch"] + b["bend"] * fine + b["lift"] * fine ** 3
    step = frame(b["azimuth"] + b["sweep"] * fine, pitch) * (b["length"] / 12)
    path = np.vstack([b["start"], b["start"] + np.cumsum((step[1:] + step[:-1]) / 2, 0)])
    spine = np.stack([np.interp(u, fine, path[:, k]) for k in range(3)], -1)
    along = unit(np.gradient(spine, axis=0))
    side = unit(np.cross(along, UP))
    up = np.cross(side, along)
    side = side * np.cos(b["roll"]) + up * np.sin(b["roll"])
    up = np.cross(side, along)
    half = b["length"] * b["width"] * widen / 2
    cx, cy = b["cell"] % 2 * 0.5, b["cell"] // 2 * 0.5
    v = cy + 0.5 * (1 - u * 0.985 - 0.005)
    lanes = np.linspace(-1, 1, across + 1)

    def colors(p, extra=1.0):
        ao, out = crown.shade(p)
        sway = np.broadcast_to((u[:, None] * (0.35 + 0.65 * np.clip(p[..., 1], 0, 1))), ao.shape)
        return np.stack([ao * extra, sway, np.full_like(ao, b["phase"]), np.zeros_like(ao)], -1), out

    drop = b["roof"] * np.abs(lanes) ** 1.3
    p = spine[:, None] + side[:, None] * (lanes * half * np.cos(b["roof"] * 0.6))[None, :, None] - up[:, None] * (drop * half)[None, :, None]
    c, out = colors(p)
    card = unit(up[:, None] + side[:, None] * (lanes * 0.6)[None, :, None])
    normal = unit(card * 0.42 + out * 0.58)
    uv = np.stack(np.broadcast_arrays(cx + 0.25 + lanes[None] * 0.25 * b["crop"], v[:, None]), -1)
    mesh.grid(p, normal, side[:, None], c, uv, foliage_layer, 1.0)

    if curtain:
        down = np.array([0, -1.0, 0]) + side * b["curtain_tilt"]
        hang = half * b["hang"]
        lanes = np.array([-0.12, 1.0])
        p = spine[:, None] + down[:, None] * (lanes * hang)[None, :, None]
        c, out = colors(p, 0.88)
        normal = unit(out + UP * 0.1)
        hand = 1 if b["phase"] > 0.5 else -1
        uv = np.stack(np.broadcast_arrays(cx + 0.25 + hand * lanes[None] * 0.25 * b["crop"], v[:, None]), -1)
        mesh.grid(p, normal, along[:, None], c, uv, foliage_layer, 1.0)


def trunk_line(rng, lean, wobble, top=1.0):
    y = np.linspace(0, top, 13)
    w = np.cumsum(rng.normal(0, wobble, (13, 2)), 0)
    w -= w[0]
    return y, np.stack([w[:, 0] + lean[0] * y ** 2, y, w[:, 1] + lean[1] * y ** 2], -1)


def conifer(spec, seed, lod):
    rng = np.random.default_rng(seed)
    mesh = Mesh()
    crown = Crown(spec["base"], spec["radius"], spec["profile"])
    ys, line = trunk_line(rng, rng.normal(0, 0.012, 2), 0.0016)
    at = lambda y: np.stack([np.interp(y, ys, line[:, k]) for k in range(3)], -1)
    thickness = lambda y: spec["girth"] * ((1 - y) ** 0.85 * 0.92 + 0.02 + 0.55 * np.exp(-y * 75))
    h = np.r_[0, 0.008, 0.02, 0.05, 0.12, np.linspace(0.22, 0.97, 7)] if lod == 0 else np.array([0, 0.03, 0.35, 0.95])
    trunk_ao = 0.95 - 0.8 * smooth(spec["base"] - 0.05, spec["base"] + 0.15, h)
    mesh.tube(at(h), thickness(h), 9 if lod == 0 else 5, LAYER[spec["bark"]], spec["bark_tile"], ao=trunk_ao)

    # Uneven crown: a few low-frequency bulges and hollows around and along the stem.
    lumps = rng.normal(0, 1, (5, 4))
    def uneven(a, y):
        s = sum(k[0] * np.sin(a * (1 + i % 3) + k[1] * 3 + y * (9 + 5 * i)) for i, k in enumerate(lumps))
        return np.clip(1 + spec["lumpy"] * s, 0.5, 1.45)

    count = spec["branches"]
    branches = []
    grid = np.linspace(0, 1, 400)
    density = np.maximum(spec["profile"](grid), 0.1) ** -0.45
    cdf = np.cumsum(density) / density.sum()
    order = np.interp((np.arange(count) + rng.uniform(0, 1, count)) / count, cdf, grid) * 0.955
    for i, t in enumerate(order):
        y = spec["base"] + t * (1 - spec["base"])
        a = i * 2.39996 + rng.normal(0, 0.35)
        length = float(crown.reach(y) * uneven(a, y) * rng.uniform(0.82, 1.14))
        if rng.random() < spec["holes"] * (1 - t):
            length *= rng.uniform(0.35, 0.6)
        pitch = spec["pitch"][0] + (spec["pitch"][1] - spec["pitch"][0]) * t ** 1.3 + rng.normal(0, 0.13)
        branches.append(dict(
            start=at(y), azimuth=a, pitch=pitch, bend=spec["bend"] * rng.uniform(0.6, 1.4), lift=spec["lift"], length=length * 1.06,
            sweep=rng.normal(0, 0.25), roll=rng.normal(0, 0.3), width=spec["width"] * rng.uniform(0.85, 1.2) * (1 + 0.35 * t),
            roof=spec["roof"] * rng.uniform(0.7, 1.3), crop=0.96, cell=int(rng.choice(3, p=spec["cells"])), phase=rng.random(),
            curtain_tilt=rng.normal(0, 0.35), hang=spec["hang"]))
    # Short, thinning boughs below the living crown, so it does not end in a clean line.
    for k in range(spec["skirt"]):
        y = spec["base"] * (1 - 0.45 * (k / spec["skirt"]) ** 1.4)
        branches.insert(0, dict(
            branches[rng.integers(count // 6)], start=at(y), azimuth=rng.uniform(0, 6.28), pitch=rng.uniform(-0.55, -0.1), cell=2,
            length=spec["radius"] * rng.uniform(0.3, 0.75) * (1 - 0.5 * k / spec["skirt"])))
    if lod == 0:
        for b in branches:
            bough(mesh, crown, b, 3, 2, True, 1.0, LAYER[spec["layer"]])
    else:
        # Straight boughs, the longer of each pair of neighbours, slightly wider to fill the same outline.
        total = spec["lod1_branches"]
        for g in range(total):
            run = branches[g * len(branches) // total:max((g + 1) * len(branches) // total, g * len(branches) // total + 1)]
            b = dict(max(run, key=lambda r: r["length"]))
            bough(mesh, crown, b, 1, 2, True, spec["lod1_widen"], LAYER[spec["layer"]])

    # Crown tip: upright crossed sprays; the hemlock leader nods over.
    size = spec["leader"]
    for k in range(3 if lod == 0 else 2):
        nod = spec["nod"]
        b = dict(start=at(1 - size * (0.92 - 0.5 * nod)), azimuth=k * np.pi / (3 if lod == 0 else 2) + 0.4 if nod == 0 else 0.7 + 0.25 * k,
                 pitch=1.5, bend=-nod * 1.2, lift=-nod * 0.9, length=size * (1 + 0.15 * nod), sweep=0.0, roll=0.0 if nod == 0 else k * 1.05, width=spec["leader_width"], roof=0.05,
                 crop=0.9, cell=3, phase=0.3, curtain_tilt=0, hang=0)
        bough(mesh, crown, b, 2, 2 if lod == 0 else 1, False, 1.0, LAYER[spec["layer"]])

    for k in range(spec["dead"] if lod == 0 else spec["dead"] // 4):
        y = spec["base"] * rng.uniform(0.35, 1.0)
        b = dict(start=at(y), azimuth=rng.uniform(0, 6.28), pitch=rng.uniform(-0.35, 0.15), bend=-0.3, lift=0.2,
                 length=spec["radius"] * rng.uniform(0.3, 0.75), sweep=rng.normal(0, 0.3), roll=rng.normal(0, 0.5), width=0.8, roof=0.2,
                 crop=0.96, cell=int(rng.integers(2, 4)), phase=rng.random(), curtain_tilt=0, hang=0)
        bough(mesh, crown, b, 2, 1, False, 1.0, LAYER["dead"])
    return mesh


def alder(spec, seed, lod):
    rng = np.random.default_rng(seed)
    mesh = Mesh()
    crown = Crown(spec["base"], spec["radius"], lambda t: np.sqrt(np.clip(1 - ((t - 0.42) / 0.6) ** 2, 0.02, 1)), 0.45)
    ys, line = trunk_line(rng, rng.normal(0, 0.05, 2), 0.006, 0.9)
    at = lambda y: np.stack([np.interp(y, ys, line[:, k]) for k in range(3)], -1)
    h = np.r_[0, 0.02, 0.06, np.linspace(0.15, 0.9, 7)] if lod == 0 else np.array([0, 0.05, 0.4, 0.85])
    girth = lambda y: spec["girth"] * ((1 - y / 0.95) * 0.95 + 0.06 + 0.4 * np.exp(-y * 60))
    mesh.tube(at(h), girth(h), 8 if lod == 0 else 5, LAYER["bark_alder"], 0.07, ao=0.95 - 0.35 * smooth(0.3, 0.6, h))
    spots = []
    limbs = spec["limbs"]
    for i in range(limbs):
        y = spec["base"] * 0.85 + (0.86 - spec["base"] * 0.85) * (i + rng.uniform(0, 0.6)) / limbs
        a = i * 2.39996 + rng.normal(0, 0.3)
        length = float(crown.reach(np.array(min(y + 0.1, 0.95)))) * rng.uniform(0.8, 1.05)
        u = np.linspace(0, 1, 6)
        pitch = rng.uniform(0.55, 0.95) - 0.35 * u
        d = frame(a + rng.normal(0, 0.3) * u, pitch)
        p = np.vstack([at(y), at(y) + np.cumsum(d[1:] * length / 5, 0)])
        r = girth(y) * 0.42 * (1 - 0.8 * u)
        if lod == 0:
            mesh.tube(p, r, 5, LAYER["bark_alder"], 0.07, rng.random(), 0.2, 0.6)
        elif i % 2 == 0:
            mesh.tube(p[[0, 2, 5]], r[[0, 2, 5]], 3, LAYER["bark_alder"], 0.07, 0.5, 0.2, 0.6)
        for k in range(spec["cards"] // limbs):
            q = rng.uniform(0.25, 1.0)
            spots.append((np.array([np.interp(q, u, p[:, j]) for j in range(3)]), a, q))
    for k in range(spec["cards"] // 9):
        spots.append((at(rng.uniform(0.6, 0.9)), rng.uniform(0, 6.28), 0.9))
    chosen = []
    for start, a, q in spots:
        az = a + rng.normal(0, 1.1)
        size = spec["card"] * rng.uniform(0.8, 1.25)
        chosen.append(dict(start=start, azimuth=az, pitch=rng.uniform(-0.3, 0.7), bend=-rng.uniform(0.2, 0.9), lift=0.0, length=size,
                           sweep=rng.normal(0, 0.3), roll=rng.normal(0, 0.55), width=0.85, roof=rng.uniform(0.1, 0.5), crop=0.98,
                           cell=int(rng.integers(4)), phase=rng.random(), curtain_tilt=0, hang=0))
    if lod:
        keep = rng.permutation(len(chosen))[:spec["lod1_cards"]]
        chosen = [dict(chosen[k], length=chosen[k]["length"] * spec["lod1_widen"]) for k in keep]
    for b in chosen:
        bough(mesh, crown, b, 2 if lod == 0 else 1, 2, False, 1.0, LAYER["alder"])
    return mesh


def snag(spec, seed, lod):
    rng = np.random.default_rng(seed)
    mesh = Mesh()
    ys, line = trunk_line(rng, rng.normal(0, 0.03, 2), 0.003)
    at = lambda y: np.stack([np.interp(y, ys, line[:, k]) for k in range(3)], -1)
    h = np.r_[0, 0.015, 0.05, np.linspace(0.15, 0.94, 8)] if lod == 0 else np.array([0, 0.04, 0.5, 0.94])
    girth = lambda y: spec["girth"] * ((1 - y) * 0.75 + 0.25 + 0.5 * np.exp(-y * 60))
    layer = LAYER["bark_snag"]
    mesh.tube(at(h), girth(h), 10 if lod == 0 else 5, layer, 0.12, ao=0.95)
    # Splintered break: shards of wood continuing the stem to uneven heights.
    for k in range(6 if lod == 0 else 2):
        a = k * 1.05 + rng.uniform(-0.2, 0.2)
        r = float(girth(0.94))
        foot = at(0.93) + np.array([np.cos(a), 0, np.sin(a)]) * r * 0.62
        tip = foot + np.array([np.cos(a) * r * 0.15, rng.uniform(0.02, 0.07), np.sin(a) * r * 0.15])
        mesh.tube([foot, (foot + tip) / 2, tip], [r * 0.45, r * 0.3, r * 0.04], 4, layer, 0.12, ao=0.9)
    crown = Crown(0.2, 0.2, lambda t: np.ones_like(t))
    for k in range(spec["limbs"] if lod == 0 else spec["limbs"] // 3):
        y = rng.uniform(0.3, 0.9)
        a = rng.uniform(0, 6.28)
        length = rng.uniform(0.03, 0.14) * (1.25 - y)
        d = frame(a, np.linspace(rng.uniform(-0.5, 0.3), rng.uniform(-0.6, 0.5), 4))
        p = np.vstack([at(y), at(y) + np.cumsum(d[1:] * length / 3, 0)])
        mesh.tube(p, float(girth(y)) * 0.2 * np.array([1, 0.7, 0.5, 0.25]), 4, layer, 0.12, rng.random(), 0.1, 0.9)
        if k % 2 == 0:
            b = dict(start=p[1], azimuth=a, pitch=-0.1, bend=-0.4, lift=0.2, length=length * 1.6, sweep=0.2, roll=rng.normal(0, 0.6), width=0.8,
                     roof=0.2, crop=0.96, cell=int(rng.integers(2)), phase=rng.random(), curtain_tilt=0, hang=0)
            bough(mesh, crown, b, 2, 1, False, 1.0, LAYER["dead"])
    return mesh


def cone(power, foot=0.16, start=0.55):
    return lambda t: (1 - t) ** power * (start + (1 - start) * smooth(0, foot, t))


SPRUCE = dict(layer="spruce", bark="bark_spruce", bark_tile=0.05, girth=0.0155, profile=cone(0.72, 0.28, 0.4), radius=0.185, width=0.62, roof=0.5, hang=0.95,
              pitch=(-0.28, 0.75), bend=-0.25, lift=0.45, lumpy=0.11, holes=0.10, cells=(0.45, 0.35, 0.2), branches=200,
              lod1_branches=112, lod1_widen=1.3, leader=0.085, leader_width=0.5, skirt=14, nod=0.0, dead=14)
HEMLOCK = dict(SPRUCE, layer="hemlock", bark="bark_hemlock", bark_tile=0.045, girth=0.0115, profile=cone(0.7, 0.3, 0.35), radius=0.155, width=0.66, roof=0.6, hang=0.85,
               pitch=(-0.12, 0.55), bend=-0.65, lift=-0.15, lumpy=0.10, holes=0.08, leader=0.08, leader_width=0.3, nod=1.0, dead=12)
DOUGLAS = dict(SPRUCE, layer="douglas", bark="bark_douglas", bark_tile=0.06, girth=0.0145, profile=cone(0.58, 0.35, 0.35), radius=0.14, width=0.62, roof=0.55, hang=0.95,
               pitch=(-0.3, 0.7), bend=-0.3, lift=0.35, lumpy=0.17, holes=0.24, cells=(0.35, 0.4, 0.25), leader=0.07, dead=20)
YOUNG = dict(SPRUCE, layer="young", bark_tile=0.12, girth=0.016, profile=cone(0.85, 0.06, 0.8), radius=0.215, width=0.62, roof=0.45, hang=0.7,
             pitch=(-0.05, 0.85), bend=-0.2, lift=0.4, lumpy=0.06, holes=0.03, cells=(0.5, 0.4, 0.1), branches=185, leader=0.15, skirt=0, dead=0)
ALDER = dict(base=0.33, radius=0.24, girth=0.0125, limbs=15, cards=285, card=0.135, lod1_cards=135, lod1_widen=1.3)
SNAG = dict(girth=0.016, limbs=16)

TREES = [
    ("spruce_a", 0, conifer, dict(SPRUCE, base=0.30), 101, 46),
    ("spruce_b", 0, conifer, dict(SPRUCE, base=0.42, radius=0.16, lumpy=0.15, holes=0.18), 102, 52),
    ("spruce_c", 0, conifer, dict(SPRUCE, base=0.10, radius=0.22, branches=230), 103, 34),
    ("hemlock_a", 1, conifer, dict(HEMLOCK, base=0.34), 111, 40),
    ("hemlock_b", 1, conifer, dict(HEMLOCK, base=0.48, radius=0.135, lumpy=0.14), 112, 44),
    ("hemlock_c", 1, conifer, dict(HEMLOCK, base=0.14, radius=0.18, branches=230), 113, 28),
    ("douglas_a", 2, conifer, dict(DOUGLAS, base=0.45), 121, 50),
    ("douglas_b", 2, conifer, dict(DOUGLAS, base=0.56, radius=0.125, lumpy=0.22, branches=180), 122, 56),
    ("douglas_c", 2, conifer, dict(DOUGLAS, base=0.24, radius=0.165, branches=230), 123, 36),
    ("alder_a", 3, alder, ALDER, 131, 20),
    ("alder_b", 3, alder, dict(ALDER, base=0.45, radius=0.20), 132, 24),
    ("alder_c", 3, alder, dict(ALDER, base=0.20, radius=0.30, limbs=15, cards=300, card=0.15), 133, 14),
    ("young_a", 4, conifer, dict(YOUNG, base=0.02), 141, 9),
    ("young_b", 4, conifer, dict(YOUNG, base=0.03, radius=0.19, layer="hemlock", lumpy=0.1, nod=0.5), 142, 12),
    ("young_c", 4, conifer, dict(YOUNG, base=0.015, radius=0.25, layer="spruce"), 143, 6),
    ("snag_a", 5, snag, SNAG, 151, 26),
    ("snag_b", 5, snag, dict(SNAG, girth=0.026, limbs=8), 152, 14),
]


def main():
    out = sys.argv[1]
    info = []
    for name, species, grow, spec, seed, height in TREES:
        record = dict(name=name, species=species, reference_height=height, crown_base=spec.get("base", 1.0))
        scale = openness = None
        for lod in (0, 1):
            mesh = grow(spec, seed, lod)
            if scale is None:
                scale = 1.0 / np.concatenate(mesh.parts)[:, 1].max()
            if lod == 0:
                foliage = Foliage(mesh)
            openness = foliage.apply(mesh, openness)
            v, triangles = mesh.save(f"{out}/{name}_lod{lod}.bin", scale)
            record[f"triangles_lod{lod}"] = triangles
            if lod == 0:
                record["radius"] = round(float(np.percentile(np.linalg.norm(v[:, [0, 2]], axis=1), 99.5)), 4)
                record["bounds_radius"] = round(float(np.linalg.norm(v[:, [0, 2]], axis=1).max()), 4)
        info.append(record)
        print(name, record["triangles_lod0"], record["triangles_lod1"], record["radius"])
    write_table(info)


def write_table(info):
    names = [("sitka_spruce", "Sitka spruce"), ("western_hemlock", "Western hemlock"), ("douglas_fir", "Douglas-fir"),
             ("red_alder", "Red alder"), ("young_conifer", "Young conifer"), ("snag", "Snag")]
    lines = ["extends RefCounted", "## Generated by tools/assets/trees.py. Lengths are fractions of the tree height unless marked metres.",
             "", "const SPECIES: Array[Dictionary] = ["]
    for index, (key, title) in enumerate(names):
        lines.append(f'\t{{"name": "{key}", "title": "{title}", "variants": [')
        for layer, r in enumerate(info):
            if r["species"] != index:
                continue
            fields = {"name": r["name"], "impostor_layer": layer, "height_m": float(r["reference_height"]), "radius": r["radius"],
                      "bounds_radius": r["bounds_radius"], "crown_base": r["crown_base"],
                      "triangles": [r["triangles_lod0"], r["triangles_lod1"]]}
            lines.append("\t\t{" + ", ".join(f'"{k}": {repr(v)}' for k, v in fields.items()).replace("'", '"') + "},")
        lines.append("\t]},")
    lines.append("]")
    root = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
    with open(f"{root}/godot/assets/vegetation/tree_table.gd", "w", newline="\n") as f:
        f.write("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()

"""Ground, road and water textures as raw mip chains for pack_textures.gd.

usage: ground.py <ambientcg dir> <poly haven dir> <cache dir>
ground_surface / road_surface layers are rgb + height; *_detail layers are normal x, normal y, roughness, occlusion.
Also rewrites godot/assets/terrain/ground_table.gd and godot/assets/roads/road_table.gd.
"""
import os
import sys
from concurrent.futures import ThreadPoolExecutor

import cv2
import numpy as np
from scipy.spatial import cKDTree

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
import mips

acg, haven, cache = sys.argv[1:4]
ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SIDE = 2048

# name, source, tile in metres, mean colour (sRGB), saturation, contrast, roughness gain, note
GROUND = [
    ("coastal_grass", "Grass004", 3.0, (0.30, 0.34, 0.17), 0.85, 0.9, 1.0, "short salt-sprayed turf"),
    ("dry_grass", "Grass004", 3.5, (0.44, 0.40, 0.24), 0.45, 1.0, 1.0, "tall summer-dry grass"),
    ("conifer_floor", "Ground023", 3.5, (0.22, 0.17, 0.125), 1.0, 0.9, 1.0, "needles, leaf litter and dark soil"),
    ("mossy_floor", "Moss001", 3.0, (0.235, 0.265, 0.12), 0.9, 0.9, 1.0, "rainforest moss carpet"),
    ("slash", "Ground071", 6.0, (0.36, 0.30, 0.235), 0.7, 0.9, 1.0, "clearcut debris and bare soil"),
    ("river_gravel", "ganges_river_pebbles", 3.0, (0.40, 0.39, 0.365), 0.55, 0.9, 1.0, "rounded river cobble"),
    ("sand", "Ground080", 4.0, (0.57, 0.52, 0.45), 0.6, 1.0, 1.0, "dry grey-tan beach sand"),
    ("wet_sand", "Ground080", 4.0, (0.27, 0.245, 0.215), 0.5, 0.8, 0.45, "dark sand below the swash line"),
    ("cliff", "Rock030", 9.0, (0.33, 0.315, 0.285), 0.35, 1.5, 1.0, "grey-brown sandstone and basalt"),
    ("mossy_rock", "aerial_rocks_04", 9.0, (0.27, 0.27, 0.165), 0.85, 0.9, 1.0, "rock broken by moss and grass"),
    ("dirt_track", "rocky_trail", 4.0, (0.41, 0.37, 0.315), 0.6, 0.9, 1.0, "packed gravel logging road"),
    ("mud", "brown_mud_03", 4.0, (0.225, 0.19, 0.155), 0.9, 0.9, 0.75, "wet churned soil"),
]
ROADS = [
    ("asphalt_fresh", "clean_asphalt", 4.0, (0.165, 0.168, 0.175), 0.4, 1.2, 1.0, "new dark asphalt"),
    ("asphalt_worn", "asphalt_01", 4.0, (0.325, 0.32, 0.31), 0.3, 1.3, 1.0, "sun-bleached asphalt"),
    ("concrete", "brushed_concrete", 4.0, (0.52, 0.505, 0.48), 0.5, 0.9, 1.0, "pavement and kerbs"),
]


def channel(path):
    return mips.load(path)[..., 0]


def source(name):
    """Returns colour, height, normal, roughness, occlusion at SIDE, tiled square if the scan is not."""
    if os.path.isdir(f"{acg}/{name}"):
        base = f"{acg}/{name}/{name}_2K-JPG_"
        ao = base + "AmbientOcclusion.jpg"
        maps = [mips.load(base + "Color.jpg")[..., :3], channel(base + "Displacement.jpg"), mips.load(base + "NormalGL.jpg")[..., :3],
                channel(base + "Roughness.jpg"), channel(ao) if os.path.exists(ao) else None]
    else:
        base = f"{haven}/{name}/"
        maps = [mips.load(base + "diffuse.jpg")[..., :3], channel(base + "displacement.png"), mips.load(base + "nor_gl.png")[..., :3],
                channel(base + "rough.jpg"), channel(base + "ao.jpg")]
    h, w = maps[0].shape[:2]
    out = []
    for m in maps:
        if m is None:
            m = np.ones((h, w), np.float32)
        out.append(cv2.resize(m, (SIDE, SIDE), interpolation=cv2.INTER_AREA))
    return out


def wrap_blur(image, sigma):
    """Wrapping blur at reduced size."""
    k = 8
    small = cv2.resize(image, (SIDE // k, SIDE // k), interpolation=cv2.INTER_AREA)
    pad = SIDE // k // 2
    small = cv2.GaussianBlur(cv2.copyMakeBorder(small, pad, pad, pad, pad, cv2.BORDER_WRAP), (0, 0), sigma / k)
    big = cv2.resize(small, (SIDE * 2, SIDE * 2), interpolation=cv2.INTER_LINEAR)
    half = SIDE // 2
    return big[half:half + SIDE, half:half + SIDE]


def litter(color, height, normal):
    """Scatters broken branches over a texture, wrapping at the edges."""
    rng = np.random.default_rng(9)
    for k in range(260):
        length = rng.uniform(40, 300) if k % 5 else rng.uniform(300, 650)
        width = max(3, length * rng.uniform(0.02, 0.055))
        a = rng.uniform(0, np.pi)
        x, y = rng.uniform(0, SIDE, 2)
        d = np.array([np.cos(a), np.sin(a)]) * length / 2
        bend = rng.normal(0, length * 0.025, 2)
        shade = np.array([0.50, 0.44, 0.37]) * rng.uniform(0.45, 1.15)
        mask = np.zeros((SIDE, SIDE), np.uint8)
        points = np.array([(x, y) - d, (x, y) + bend, (x, y) + d])
        for ox in (-SIDE, 0, SIDE):
            for oy in (-SIDE, 0, SIDE):
                q = points + [ox, oy]
                if (q.max(0) > -50).all() and (q.min(0) < SIDE + 50).all():
                    cv2.polylines(mask, [(q * 16).astype(np.int32)], False, 255, int(width), cv2.LINE_AA, 4)
        x0, x1 = np.flatnonzero(mask.any(0))[[0, -1]]
        y0, y1 = np.flatnonzero(mask.any(1))[[0, -1]]
        r = np.s_[y0:y1 + 1, x0:x1 + 1]
        m = (mask[r] / 255.0)[..., None].astype(np.float32)
        shadow = cv2.GaussianBlur(m, (0, 0), 5)[..., None]
        color[r] *= 1 - 0.35 * shadow
        color[r] = color[r] * (1 - m) + shade * m
        height[r] = np.maximum(height[r], m[..., 0] * (0.6 + 0.3 * rng.random()))
        across = cv2.Sobel(cv2.GaussianBlur(m, (0, 0), 2), cv2.CV_32F, 1, 0), cv2.Sobel(cv2.GaussianBlur(m, (0, 0), 2), cv2.CV_32F, 0, 1)
        normal[r][..., 0] -= across[0] * 0.4
        normal[r][..., 1] += across[1] * 0.4
    return color, height, normal


def surface(entry):
    name, asset, _, mean, saturation, contrast, gain, _ = entry
    color, height, normal, rough, ao = source(asset)
    if name == "slash":
        color, height, normal = litter(color.copy(), height.copy(), normal.copy())
    # Flatten broad light and dark areas: they are what makes tiling visible.
    broad = wrap_blur(color, SIDE / 9)
    color = color * (color.mean((0, 1)) / np.maximum(broad, 0.02)) ** 0.85
    grey = color.mean(-1, keepdims=True)
    color = grey + (color - grey) * saturation
    color = (color - color.mean((0, 1))) * contrast + np.array(mean, np.float32)
    height = height - wrap_blur(height, SIDE / 6)
    low, high = np.percentile(height, [0.5, 99.5])
    height = np.clip((height - low) / max(high - low, 1e-4), 0, 1)
    surface_chain = mips.chain(np.dstack([color.clip(0, 1), height]))
    detail = np.dstack([normal[..., 0].clip(0, 1), normal[..., 1].clip(0, 1), np.clip(rough * gain, 0, 1), ao])
    linear = mips.to_linear(color.clip(0, 1)).mean((0, 1))
    print(name, "mean", color.clip(0, 1).mean((0, 1)).round(3), flush=True)
    return surface_chain, mips.chain(detail, False), linear


def table(path, comment, entries, means):
    lines = ["extends RefCounted", "## Generated by tools/assets/ground.py.", comment, "", "const LAYERS: Array[Dictionary] = ["]
    for (name, _, tile, *_, note), m in zip(entries, means):
        lines.append(f'\t{{"name": "{name}", "tile_m": {tile}, "mean_linear": Color({m[0]:.4f}, {m[1]:.4f}, {m[2]:.4f})}}, # {note}')
    lines.append("]")
    with open(path, "w", newline="\n") as f:
        f.write("\n".join(lines) + "\n")


def spectrum(tile, wavelengths, seed, direction, spread):
    """Height field of wind waves that tiles exactly, in metres, with its slopes."""
    n = 1024
    k = np.fft.fftfreq(n, tile / n) * 2 * np.pi
    kx, kz = np.meshgrid(k, k)
    length = np.hypot(kx, kz)
    length[0, 0] = 1
    lo, hi = 2 * np.pi / wavelengths[1], 2 * np.pi / wavelengths[0]
    align = np.abs((kx * direction[0] + kz * direction[1]) / length)
    power = np.exp(-(lo / length) ** 2) * np.exp(-(length / hi) ** 2) / length ** 3.4 * (spread + align ** 2)
    power[0, 0] = 0
    rng = np.random.default_rng(seed)
    amplitude = np.sqrt(power) * (rng.normal(size=(n, n)) + 1j * rng.normal(size=(n, n)))
    field = [np.fft.ifft2(amplitude * f).real for f in (1, 1j * kx, 1j * kz)]
    slope = np.sqrt((field[1] ** 2 + field[2] ** 2).mean())
    return [f / slope for f in field]


def water():
    chains = []
    for tile, waves, seed, rms in ((48.0, (0.9, 6.5), 3, 0.16), (6.0, (0.1, 0.8), 4, 0.20)):
        h, sx, sz = spectrum(tile, waves, seed, (0.8, 0.6), 0.25)
        n = np.dstack([-sx * rms, np.ones_like(h), -sz * rms])
        n /= np.linalg.norm(n, axis=-1, keepdims=True)
        h = (h - h.min()) / (h.max() - h.min())
        chains.append(mips.chain(np.dstack([n[..., 0] * 0.5 + 0.5, n[..., 2] * 0.5 + 0.5, h, np.ones_like(h)]), False))
    mips.write(f"{cache}/water_waves.raw", 1024, 1024, chains)


def cells(count, seed, warp):
    """Distance between nearest and second nearest point of a wrapping point set: bright along cell walls."""
    n = 1024
    rng = np.random.default_rng(seed)
    points = rng.uniform(0, n, (count, 2))
    y, x = np.mgrid[0:n, 0:n].astype(np.float32)
    at = np.stack([(x + warp[0]) % n, (y + warp[1]) % n], -1).reshape(-1, 2)
    d, _ = cKDTree(points, boxsize=n).query(at, k=2, workers=4)
    gap = (d[:, 1] - d[:, 0]).reshape(n, n) / np.sqrt(n * n / count)
    return gap


def foam():
    n = 1024
    rng = np.random.default_rng(2)
    k = np.hypot(*np.meshgrid(np.fft.fftfreq(n, 1 / n), np.fft.fftfreq(n, 1 / n)))
    k[0, 0] = 1
    def noise(power, low):
        f = np.fft.ifft2(np.fft.fft2(rng.normal(size=(n, n))) * k ** -power * (k >= low)).real
        return f / f.std()
    warp = noise(2.2, 2) * 11, noise(2.2, 2) * 11
    lace = sum(w * np.exp(-(cells(c, s, warp) / t) ** 1.3) for c, s, t, w in ((90, 1, 0.16, 0.8), (420, 2, 0.2, 0.6), (1800, 3, 0.25, 0.4)))
    patches = np.clip(0.55 + 0.35 * noise(1.9, 1), 0, 1)
    lace = np.clip(lace * (0.35 + patches) - 0.25, 0, 1)
    bubbles = np.clip(1 - cells(14000, 5, (warp[0] * 0.3, warp[1] * 0.3)) * 1.3, 0, 1) * np.clip(0.7 + 0.25 * noise(1.5, 3), 0, 1)
    mips.write(f"{cache}/water_foam.raw", n, n, [mips.chain(np.dstack([lace, bubbles, np.zeros((n, n)), np.ones((n, n))]), False)])


def markings():
    """White stencils with worn edges, R only. Layer order matches MARKINGS in the road library."""
    n, over = 512, 4
    rng = np.random.default_rng(6)
    layers = []

    def arrow(m, parts):
        size = n * over
        def poly(p):
            cv2.fillPoly(m, [(np.array(p) * size).astype(np.int32)], 255)
        poly([(0.46, 0.97), (0.54, 0.97), (0.54, 0.35), (0.46, 0.35)])
        if "s" in parts:
            poly([(0.46, 0.5), (0.54, 0.5), (0.54, 0.28), (0.46, 0.28)])
            poly([(0.5, 0.03), (0.64, 0.30), (0.36, 0.30)])
        for side, key in ((-1, "l"), (1, "r")):
            if key in parts:
                f = lambda x, y: (0.5 + side * (x - 0.5), y)
                poly([f(0.46, 0.60), f(0.54, 0.66), f(0.72, 0.51), f(0.68, 0.43)])
                poly([f(0.62, 0.33), f(0.95, 0.34), f(0.80, 0.63)])

    for kind in ("s", "l", "r", "sl", "sr", "crosswalk", "stop", "yield"):
        m = np.zeros((n * over, n * over), np.uint8)
        if kind == "crosswalk":
            for i in range(4):
                m[:, int((i + 0.25) / 4 * n * over):int((i + 0.75) / 4 * n * over)] = 255
        elif kind == "stop":
            m[int(0.1 * n * over):int(0.9 * n * over)] = 255
        elif kind == "yield":
            for i in range(4):
                x = np.array([i / 4 + 0.04, i / 4 + 0.21, i / 4 + 0.125])
                cv2.fillPoly(m, [(np.stack([x, [0.9, 0.9, 0.1]], -1) * n * over).astype(np.int32)], 255)
        else:
            arrow(m, kind)
        a = cv2.resize(m, (n, n), interpolation=cv2.INTER_AREA).astype(np.float32) / 255
        grain = cv2.GaussianBlur(rng.normal(size=(n, n)).astype(np.float32), (0, 0), 1.2) * 4
        patch = cv2.GaussianBlur(rng.normal(size=(n, n)).astype(np.float32), (0, 0), 14) * 30
        a = a * np.clip(0.9 - 0.55 * np.clip(grain * 0.5 + patch * 0.5 - 0.7, 0, 1.5), 0.1, 1)
        layers.append(mips.chain(np.dstack([a, a, a, np.ones_like(a)]), False))
    mips.write(f"{cache}/markings.raw", n, n, layers)


def main():
    with ThreadPoolExecutor(3) as pool:
        ground = list(pool.map(surface, GROUND))
        roads = list(pool.map(surface, ROADS))
    for name, done in (("ground", ground), ("road", roads)):
        mips.write(f"{cache}/{name}_surface.raw", SIDE, SIDE, [d[0] for d in done])
        mips.write(f"{cache}/{name}_detail.raw", SIDE, SIDE, [d[1] for d in done])
    table(f"{ROOT}/godot/assets/terrain/ground_table.gd", "## mean_linear is the layer's average colour: divide by it to recolour a layer towards map imagery.", GROUND, [d[2] for d in ground])
    table(f"{ROOT}/godot/assets/roads/road_table.gd", "## mean_linear is the layer's average colour.", ROADS, [d[2] for d in roads])
    water()
    foam()
    markings()


main()

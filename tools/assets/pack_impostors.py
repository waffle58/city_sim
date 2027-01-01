"""usage: pack_impostors.py <cache dir>   Oversampled captures -> impostor_albedo.raw, impostor_normal.raw."""
import os
import re
import sys
from concurrent.futures import ThreadPoolExecutor

import cv2
import numpy as np

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
import mips

GRID, FRAME_W, FRAME_H, OVERSAMPLE = 10, 128, 256, 3
W, H = GRID * FRAME_W, GRID * FRAME_H
here = os.path.dirname(os.path.abspath(__file__))
cache = sys.argv[1]
names = re.findall(r'"name": "(\w+)", "impostor_layer"', open(f"{here}/../../godot/assets/vegetation/tree_table.gd").read())


def bleed(color, alpha):
    """Fills empty texels from their surroundings, frame by frame so neighbours do not mix."""
    out = np.zeros_like(color)
    for j in range(GRID):
        for i in range(GRID):
            r = np.s_[j * FRAME_H:(j + 1) * FRAME_H, i * FRAME_W:(i + 1) * FRAME_W]
            a = alpha[r][..., None]
            c = color[r] * a
            have = np.clip(a * 4, 0, 1)
            fill = color[r] * have
            for sigma in (1.5, 5, 16, 60):
                w = cv2.GaussianBlur(a[..., 0], (0, 0), sigma)[..., None]
                take = (1 - have) * np.clip(w * 30, 0, 1)
                fill += take * cv2.GaussianBlur(c, (0, 0), sigma) / np.maximum(w, 1e-5)
                have += take
            mean = c.sum((0, 1)) / max(a.sum(), 1e-3)
            out[r] = fill + (1 - have) * mean
    return out


def reduce(path):
    size = (W * OVERSAMPLE, H * OVERSAMPLE)
    image = np.fromfile(path, np.uint8).reshape(size[1], size[0], 4).astype(np.float32) / 255
    alpha = (image[..., 3] > 0.5).astype(np.float32)
    return image[..., :3], alpha


def shrink(color, alpha):
    a = cv2.resize(alpha, (W, H), interpolation=cv2.INTER_AREA)
    c = cv2.resize(color * alpha[..., None], (W, H), interpolation=cv2.INTER_AREA) / np.maximum(a, 1e-4)[..., None]
    return c, a


def process(name):
    color, alpha = reduce(f"{cache}/impostor_{name}_0.rgba")
    c, a = shrink(mips.to_linear(color).astype(np.float32), alpha)
    c = mips.to_srgb(bleed(c, a))
    # A little sharpening makes up for the resolution lost against the mesh.
    c = np.clip(c + 0.4 * (c - cv2.GaussianBlur(c, (0, 0), 1.2)), 0, 1)
    albedo = mips.chain(np.dstack([c, a]), True, (GRID, GRID))
    color, alpha = reduce(f"{cache}/impostor_{name}_1.rgba")
    n, _ = shrink(color, alpha)
    openness, alpha = reduce(f"{cache}/impostor_{name}_2.rgba")
    o, _ = shrink(openness, alpha)
    light = o[..., 0] * overhang(n[..., 2], a)
    n = bleed(n, a)
    light = bleed(np.dstack([light] * 3), a)[..., 0]
    return albedo, mips.chain(np.dstack([n, light]), False)


def overhang(depth, alpha):
    """Darkens what lies behind and below nearer boughs: the self-shadow a flat card cannot cast."""
    out = np.ones_like(depth)
    for j in range(GRID):
        for i in range(GRID):
            r = np.s_[j * FRAME_H:(j + 1) * FRAME_H, i * FRAME_W:(i + 1) * FRAME_W]
            a, d = alpha[r], depth[r]
            above = np.zeros((31, 1), np.float32)
            above[16:, 0] = np.linspace(0, 1, 15)
            kernel = cv2.GaussianBlur(cv2.copyMakeBorder(above, 0, 0, 7, 7, cv2.BORDER_CONSTANT), (0, 0), 2.0)
            kernel = kernel[::-1] / kernel.sum()
            w = cv2.filter2D(a, -1, kernel, borderType=cv2.BORDER_CONSTANT)
            over = cv2.filter2D(d * a, -1, kernel, borderType=cv2.BORDER_CONSTANT) / np.maximum(w, 0.05)
            hidden = np.clip((over - d) / 0.055, -0.6, 1) * np.clip(w * 2, 0, 1)
            out[r] = 0.72 - 0.45 * hidden
    return np.clip(out, 0.15, 1)


with ThreadPoolExecutor(2) as pool:
    done = list(pool.map(process, names))
mips.write(f"{cache}/impostor_albedo.raw", W, H, [d[0] for d in done])
mips.write(f"{cache}/impostor_normal.raw", W, H, [d[1] for d in done])
print(len(done), "layers")

"""usage: pack_canopy.py <cache dir>   Canopy captures -> canopy_albedo.raw (rgb, height) and canopy_normal.raw (nx, nz, open)."""
import os
import sys

import cv2
import numpy as np

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
import mips

SIDE, CAPTURE, TILE = 2048, 4096, 256.0
RANGE = [48.0, 42.0, 11.0]
FLOOR = np.array([0.052, 0.058, 0.030], np.float32)
cache = sys.argv[1]


def half(image):
    return cv2.resize(image, (SIDE, SIDE), interpolation=cv2.INTER_AREA)


def blur(image, metres):
    sigma = metres / TILE * SIDE
    pad = int(sigma * 3) + 1
    return cv2.GaussianBlur(cv2.copyMakeBorder(image, pad, pad, pad, pad, cv2.BORDER_WRAP), (0, 0), sigma)[pad:-pad, pad:-pad]


albedo, normal = [], []
for index in range(3):
    layer = {p: np.fromfile(f"{cache}/canopy_{index}_{p}.rgba", np.uint8).reshape(CAPTURE, CAPTURE, 4).astype(np.float32) / 255 for p in (0, 2, 3, 4)}
    alpha = (layer[0][..., 3:] > 0.5).astype(np.float32)
    cover = half(alpha)[..., None]
    mix = lambda color, empty: half(color * alpha) + (1 - cover) * empty
    height = half(layer[4][..., 0] * alpha[..., 0])
    n = mix(layer[3][..., :3], np.array([0.5, 1.0, 0.5], np.float32)) * 2 - 1
    n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-3)
    crown = RANGE[index] / 48.0
    relative = (height - blur(height, 2.5 * crown + 0.8)) * RANGE[index] / (7.0 * crown)
    light = half(layer[2][..., 0] * alpha[..., 0]) * np.clip(0.52 + 0.75 * relative, 0.04, 1.05)
    color = mips.to_srgb(mix(mips.to_linear(layer[0][..., :3]).astype(np.float32), FLOOR * 0.35))
    albedo.append(mips.chain(np.dstack([color, height])))
    normal.append(mips.chain(np.dstack([n[..., 0] * 0.5 + 0.5, n[..., 2] * 0.5 + 0.5, np.clip(light, 0, 1), np.ones_like(light)]), False))
    print(index, "cover %.2f height %.1f m mean, albedo" % (cover.mean(), height.mean() * RANGE[index]), color.mean((0, 1)).round(3))
mips.write(f"{cache}/canopy_albedo.raw", SIDE, SIDE, albedo)
mips.write(f"{cache}/canopy_normal.raw", SIDE, SIDE, normal)

"""Mip chains that keep leaves the same apparent density at every distance, written raw for the baker.

Raw layout: u32 width, height, layers, then each layer's full RGBA8 mip chain.
"""
import cv2
import numpy as np


def to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def to_srgb(c):
    c = np.clip(c, 0, 1)
    return np.where(c <= 0.0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - 0.055)


def chain(image, srgb=True, tiles=None, threshold=0.5):
    """image: float RGBA 0..1. tiles=(columns, rows) makes alpha a cut-out whose coverage is kept per tile."""
    h, w = image.shape[:2]
    base = image.astype(np.float32).copy()
    if srgb:
        base[..., :3] = to_linear(base[..., :3])
    weight = np.clip(base[..., 3:4], 0.004, 1) if tiles else np.ones((h, w, 1), np.float32)
    color, alpha = base[..., :3] * weight, base[..., 3]
    coverage = {}
    levels = []
    level = 0
    while True:
        lw, lh = max(1, w >> level), max(1, h >> level)
        if level:
            size = (lw, lh)
            color = cv2.resize(color, size, interpolation=cv2.INTER_AREA).reshape(lh, lw, 3)
            weight = cv2.resize(weight, size, interpolation=cv2.INTER_AREA).reshape(lh, lw, 1)
            alpha = cv2.resize(alpha, size, interpolation=cv2.INTER_AREA).reshape(lh, lw)
        rgb, a = color / weight, alpha.copy()
        if tiles:
            for j in range(tiles[1]):
                for i in range(tiles[0]):
                    r = np.s_[lh * j // tiles[1]:lh * (j + 1) // tiles[1], lw * i // tiles[0]:lw * (i + 1) // tiles[0]]
                    part = a[r]
                    if not part.size:
                        continue
                    if level == 0:
                        coverage[i, j] = float((part > threshold).mean())
                    elif 0.001 < coverage[i, j] < 0.999:
                        q = float(np.quantile(part, 1 - coverage[i, j]))
                        a[r] = np.clip(part * np.clip(threshold / max(q, 1e-3), 0.7, 5.0), 0, 1)
        rgb = to_srgb(rgb) if srgb else rgb
        levels.append((np.dstack([rgb, a]).clip(0, 1) * 255 + 0.5).astype(np.uint8).tobytes())
        if lw == 1 and lh == 1:
            return b"".join(levels)
        level += 1


def write(path, width, height, chains):
    with open(path, "wb") as f:
        np.array([width, height, len(chains)], "<u4").tofile(f)
        for c in chains:
            f.write(c)


def load(path, alpha=1.0):
    """PNG/JPG to float RGBA."""
    raw = cv2.imread(path, cv2.IMREAD_UNCHANGED)
    image = raw.astype(np.float32) / np.iinfo(raw.dtype).max
    if image.ndim == 2:
        image = np.dstack([image] * 3)
    if image.shape[2] == 3:
        image = np.dstack([image, np.full(image.shape[:2], alpha, np.float32)])
    return image[..., [2, 1, 0, 3]]

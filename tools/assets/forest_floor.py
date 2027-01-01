"""Remakes the forest floor layers conifer_floor (2) and mossy_floor (3) of the ground textures.

The plain scans showed maple leaves under conifers and moss as bright green sprigs. Here needles, twigs and
cones are drawn over the mud scan (layer 11), and dull olive cushions of the moss scan lie on that.
Run after ground.py, which still writes the plain ones; `edit` is godot/dev/bake/edit_layer.gd:
  edit out ground_surface.res <dir>/ground_ 3 11
  edit out ground_detail.res <dir>/detail_ 3 11
  python tools/assets/forest_floor.py <dir>
  edit in ground_surface.res <dir>/surface_2.raw 2      (and surface_3; detail_2, detail_3 into ground_detail.res)
then put the printed means in godot/assets/terrain/ground_table.gd. Keep a copy of layer 3 before the first run.
"""
import os
import sys

import cv2
import numpy as np

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
import mips

cache = sys.argv[1]
mud, moss = mips.load(f"{cache}/ground_11.png"), mips.load(f"{cache}/ground_3.png")
mud_detail, moss_detail = mips.load(f"{cache}/detail_11.png"), mips.load(f"{cache}/detail_3.png")
side = mud.shape[0]
rng = np.random.default_rng(4)
freq = np.hypot(*np.meshgrid(np.fft.fftfreq(side, 1 / side), np.fft.fftfreq(side, 1 / side)))
freq[0, 0] = 1


def noise(power, low, high):
    """Noise that tiles, mean 0, deviation 1. Limits in waves per tile."""
    f = np.fft.ifft2(np.fft.fft2(rng.normal(size=(side, side))) * freq ** -power * (freq > low) * (freq < high)).real
    return (f / f.std()).astype(np.float32)


def strokes(color, height, count, length, width, tones, lift):
    """Draws short bent strokes in batches, wrapping at the edges."""
    for batch in range(24):
        mask = np.zeros((side, side), np.uint8)
        n = count // 24
        at, a = rng.uniform(0, side, (n, 2)), rng.uniform(0, 2 * np.pi, n)
        d = np.stack([np.cos(a), np.sin(a)], -1) * rng.uniform(*length, n)[:, None] / 2
        bend = np.stack([-d[:, 1], d[:, 0]], -1) * rng.normal(0, np.where(length[1] > 100, 0.05, 0.14), n)[:, None]
        lines = np.stack([at - d, at + bend, at + d], 1)
        for ox in (-side, 0, side):
            for oy in (-side, 0, side):
                q = lines + [ox, oy]
                near = ((q.max(1) > 0) & (q.min(1) < side)).all(-1)
                cv2.polylines(mask, list((q[near] * 16).astype(np.int32)), False, 255, width, cv2.LINE_AA, 4)
        m = mask.astype(np.float32)[..., None] / 255
        shadow = np.roll(cv2.GaussianBlur(m, (0, 0), 1.6), (2, 1), (0, 1))[..., None]
        tone = np.array(tones[batch % len(tones)], np.float32) * rng.uniform(0.85, 1.35)
        color *= 1 - 0.3 * shadow
        color[:] = color * (1 - m) + tone * m
        height[:] = np.maximum(height * (1 - 0.02), height + m[..., 0] * lift * 0.12)


def normals(height, strength):
    smooth = cv2.GaussianBlur(height, (0, 0), 0.8)
    x = (np.roll(smooth, -1, 1) - np.roll(smooth, 1, 1)) * strength
    y = (np.roll(smooth, -1, 0) - np.roll(smooth, 1, 0)) * strength
    z = 1 / np.sqrt(1 + x * x + y * y)
    return np.dstack([0.5 - 0.5 * x * z, 0.5 + 0.5 * y * z])


def finish(layer, color, height, normal, rough, ao):
    if layer == 2:
        color = color * np.array([0.97, 1.05, 1.14], np.float32)  # old needles are greyer than fresh ones
    low, high = np.percentile(height, [0.5, 99.5])
    image = np.dstack([color, (height - low) / (high - low)]).clip(0, 1).astype(np.float32)
    detail = np.dstack([normal, rough, ao]).clip(0, 1).astype(np.float32)
    mips.write(f"{cache}/surface_{layer}.raw", side, side, [mips.chain(image)])
    mips.write(f"{cache}/detail_{layer}.raw", side, side, [mips.chain(detail, False)])
    print(layer, "mean_linear", mips.to_linear(image[..., :3]).mean((0, 1)).round(4))
    return image


# Conifer floor. The tile is 3.5 m, so a pixel is 1.7 mm and a needle 15 to 40 mm.
grey = mud[..., :3].mean(-1, keepdims=True)
color = np.array([0.225, 0.168, 0.122], np.float32) * (1 + (grey / grey.mean() - 1) * 0.5)
height = mud[..., 3] * 0.35
strokes(color, height, 26000, (9, 24), 2, [(0.20, 0.145, 0.095), (0.27, 0.185, 0.11), (0.23, 0.16, 0.10)], 0.5)
strokes(color, height, 30000, (9, 24), 1, [(0.36, 0.25, 0.145), (0.30, 0.20, 0.12), (0.40, 0.30, 0.18), (0.25, 0.205, 0.11)], 0.8)
strokes(color, height, 260, (40, 170), 4, [(0.25, 0.20, 0.16), (0.31, 0.27, 0.22)], 2.0)
strokes(color, height, 24, (120, 330), 5, [(0.23, 0.185, 0.15), (0.30, 0.255, 0.21)], 3.0)
patches = noise(1.4, 2, 40)
color *= 1 + 0.07 * patches[..., None]
floor = finish(2, color, height, normals(height, 9.0), 0.94 + 0 * height, np.clip(0.72 + height * 0.35, 0, 1))

# Moss: cushions from a tenth of the tile down to a hand's width, needles showing between.
field = noise(1.7, 5, 160)
cover = np.clip(field * 0.9 + 0.75 + (moss[..., 3] - 0.5) * 0.7, 0, 1)
cover = (cover * cover * (3 - 2 * cover))[..., None]
fine = noise(0.6, 90, 700)  # the nap of the moss
light = 1 + 0.11 * fine + 0.12 * field
mossy = np.array([0.262, 0.255, 0.125], np.float32) * light[..., None]
mossy[..., 0] += 0.010 * noise(1.2, 6, 60)
color = floor[..., :3] * (1 - cover) + mossy * cover
strokes(color, height, 3800, (9, 24), 1, [(0.34, 0.24, 0.14), (0.28, 0.19, 0.11)], 0.4)
bumps = floor[..., 3] * (1 - cover[..., 0]) * 0.6 + cover[..., 0] * (0.55 + 0.10 * field + 0.035 * fine)
moss_image = finish(3, color, bumps, normals(bumps, 7.0), 0.96 + 0 * bumps, np.clip(0.7 + bumps * 0.4, 0, 1))

view = np.hstack([cv2.resize(i[:1024, :1024, 2::-1], (500, 500), interpolation=cv2.INTER_AREA) for i in (floor, moss_image)])
cv2.imwrite(f"{cache}/forest_floor.png", (view * 255).astype(np.uint8))

"""usage: seam_tone.py <captures/label> [sheet.png]   Mean colour and contrast by distance for the pictures of dev/seam.tscn.
Compares single trees and the forest skin over the same ground, so 1.00 means no difference at the seam."""
import glob
import os
import sys

import numpy as np
from PIL import Image

folder = sys.argv[1]
GRID = (108, 192)
BANDS = [900, 1300, 1700, 2100, 2350, 2600, 3000, 3500, 4100]


def picture(path):
    image = np.asarray(Image.open(path).convert("RGB"), np.float32) / 255
    return np.where(image <= 0.04045, image / 12.92, ((image + 0.055) / 1.055) ** 2.4)


def blocks(image, take):
    h, w = image.shape[0] // GRID[0], image.shape[1] // GRID[1]
    return take(image[: h * GRID[0], : w * GRID[1]].reshape(GRID[0], h, GRID[1], w, -1), (1, 3))


for path in sorted(glob.glob(folder + "/*.dist")):
    view = os.path.basename(path)[:-5]
    away = np.fromfile(path, np.float32).reshape(GRID)
    for first in sorted(glob.glob(f"{folder}/{view}_*_now.png")):
        stem = first[:-8]
        print(os.path.basename(stem), "  band: now luma rgb/luma, then ratio to trees: luma r g b, contrast")
        means, spreads = {}, {}
        for mode in ("now", "trees", "skin"):
            if os.path.exists(f"{stem}_{mode}.png"):
                image = picture(f"{stem}_{mode}.png")
                means[mode] = blocks(image, np.mean)
                luma = image @ np.array([0.21, 0.72, 0.07], np.float32)
                spreads[mode] = blocks(luma[..., None], np.std)[..., 0]
        for low, high in zip(BANDS, BANDS[1:]):
            here = (away >= low) & (away < high)
            if here.sum() < 60:
                continue
            line = f"  {low:5d}-{high:<5d}"
            now = means["now"][here].mean(0)
            line += "  now %.4f" % (now @ [0.21, 0.72, 0.07]) + " (%.2f %.2f %.2f)" % tuple(now / (now @ [0.21, 0.72, 0.07])) + " c%.3f" % (spreads["now"][here].mean() / now.mean())
            if "trees" in means:
                base = means["trees"][here].mean(0)
                for mode in [mode for mode in ("now", "skin") if mode in means]:
                    ratio = means[mode][here].mean(0) / base
                    off = np.abs(means[mode][here] / np.maximum(means["trees"][here], 1e-4) - 1).mean()
                    line += f" | {mode} %.2f (%.2f %.2f %.2f) c%.2f off%.2f" % (
                        (means[mode][here].mean(0) @ [0.21, 0.72, 0.07]) / (base @ [0.21, 0.72, 0.07]), *ratio,
                        (spreads[mode][here].mean() / means[mode][here].mean()) / (spreads["trees"][here].mean() / base.mean()), off)
            print(line)
if len(sys.argv) > 2:
    names = sorted(glob.glob(folder + "/*.png"))
    tiles = [Image.open(name).convert("RGB").resize((640, 360), Image.LANCZOS) for name in names]
    sheet = Image.new("RGB", (1920, 360 * ((len(tiles) + 2) // 3)))
    for i, tile in enumerate(tiles):
        sheet.paste(tile, (i % 3 * 640, i // 3 * 360))
    sheet.save(sys.argv[2])

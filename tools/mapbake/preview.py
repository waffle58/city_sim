"""Renders a baked .csmap to PNGs for inspection: python preview.py FILE OUT_DIR"""
import sys
from pathlib import Path

import cv2
import numpy as np

import csmap

ROAD_BGR = [(0, 0, 230), (0, 70, 240), (0, 130, 240), (0, 190, 240), (60, 220, 240), (120, 220, 220), (90, 130, 170), (40, 40, 40)]
VIEWS = {  # name: centre x, centre z, metres across, drawn with overlay
    "flattery_coast": (-5400, -14600, 7200), "ozette": (-1800, 11500, 7200), "ozette_coast": (-6300, 7000, 7200),
    "hoko_valley": (16500, -3500, 7200), "hoko_mouth": (18800, -6200, 3000), "clearcuts": (5500, 1500, 7200),
    "neah_bay": (200, -15000, 4800), "old_survey": (14500, 9500, 7200), "tsooyess": (-2600, -10000, 4800),
}


def hillshade(z, spacing):
    gz, gx = np.gradient(z, spacing)
    n = 1 / np.sqrt(1 + gx * gx + gz * gz)
    return np.clip((0.5 * gx + 0.5 * gz + 0.72) * n * 235, 0, 255)


def layer(m, tag):
    h = m[tag]
    return h["off"] + h["raw"].astype(np.float32) * h["scale"] - m["sea"], h["ox"], h["spacing"]


def view(m, cx, cz, width, px=900):
    z, origin, sp = layer(m, "HGT0")
    n = int(width / sp)
    r0, c0 = (min(max(int((v - width / 2 - origin) / sp), 0), z.shape[0] - n) for v in (cz, cx))
    cx, cz = (origin + o * sp + width / 2 for o in (c0, r0))
    # Shaded at the map's own samples, then enlarged, so no resampling pattern shows.
    native = z[r0 : r0 + n, c0 : c0 + n]
    shade = cv2.resize(hillshade(native, sp), (px, px), interpolation=cv2.INTER_LINEAR)
    h = cv2.resize(native, (px, px), interpolation=cv2.INTER_LINEAR)
    c = m["COLR"]
    k = width / px / c["spacing"]
    aff = np.float64([[k, 0, (cx - width / 2 - c["ox"]) / c["spacing"]], [0, k, (cz - width / 2 - c["oz"]) / c["spacing"]]])
    rgb = cv2.warpAffine(c["data"], aff, (px, px), flags=cv2.INTER_LINEAR | cv2.WARP_INVERSE_MAP)[..., ::-1].astype(np.float32)
    colour = rgb * (0.35 + shade[..., None] / 235 * 0.9)
    relief = np.dstack([shade] * 3)
    to = lambda p: np.round((np.asarray(p)[:, :2] - [cx - width / 2, cz - width / 2]) / width * px * 16).astype(np.int32)
    sea = (h < 0)[..., None]
    relief = np.where(sea, relief * 0.4 + np.float32([150, 110, 50]), relief)
    lake = np.zeros((px, px), np.uint8)
    for l in m["LAKE"]:
        cv2.fillPoly(lake, [to(r) for r in l["rings"]], 1, cv2.LINE_8, 4)
    for img in (relief, colour):
        img[lake > 0] = img[lake > 0] * 0.35 + np.float32([140, 90, 40])
    colour = np.where(sea, colour * 0.45 + np.float32([95, 70, 30]), colour)
    relief, colour = (np.ascontiguousarray(i.clip(0, 255).astype(np.uint8)) for i in (relief, colour))
    plain = colour.copy()
    for r in m["ROAD"]:
        cv2.polylines(relief, [to(r["pts"][:, [0, 2]])], False, (255, 0, 255) if r["bridge"] else ROAD_BGR[r["cls"]],
                      2 if r["bridge"] else 1, cv2.LINE_AA, 4)
    for r in m["RIVR"]:
        w = max(1, int(round(r["pts"][:, 3].mean() / width * px)))
        cv2.polylines(relief, [to(r["pts"])], False, (230, 140, 30), w, cv2.LINE_AA, 4)
    return relief, plain


def main():
    m = csmap.read(sys.argv[1])
    out = Path(sys.argv[2])
    out.mkdir(parents=True, exist_ok=True)
    for name, (x, z, w) in VIEWS.items():
        relief, colour = view(m, x, z, w)
        cv2.imwrite(str(out / f"{name}.png"), np.hstack([relief, colour]))
    for tag in ("HGT0", "HGT1"):
        z, _, sp = layer(m, tag)
        s = hillshade(z, sp)
        img = np.dstack([s] * 3)
        img = np.where((z < 0)[..., None], img * 0.4 + np.float32([150, 110, 50]), img).clip(0, 255).astype(np.uint8)
        cv2.imwrite(str(out / f"hillshade_{tag}.png"), cv2.resize(img, (1280, 1280), interpolation=cv2.INTER_AREA))
    for tag in ("COLR", "COL1"):
        cv2.imwrite(str(out / f"{tag}.png"), cv2.resize(m[tag]["data"][..., ::-1], (1280, 1280), interpolation=cv2.INTER_AREA))
    k = m["MASK"]["data"]
    small = cv2.resize(k, (1280, 1280), interpolation=cv2.INTER_AREA)
    cv2.imwrite(str(out / "MASK_height_cover_sand.png"), small[..., [3, 0, 1]])
    cv2.imwrite(str(out / "MASK_rock.png"), small[..., 2])


if __name__ == "__main__":
    main()

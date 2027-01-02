"""Last stage: a sea bed deep enough for ships close to shore, and no deeper than the game needs.

Usage: python tools/mapbake/seafloor.py IN.csmap OUT.csmap
Changes only cells of HGT0 and HGT1 in the open sea, KEEP_M or more from any land or river. Their encoding and
every other section are copied byte for byte. IN must be a map this stage has not treated yet.
"""
import struct
import sys

import cv2
import numpy as np

import csmap
import grid as g

VERSION = 2  # map id; raise it whenever a changed map ships

KEEP_M = 90.0  # surf, beaches and the foam collar stay as surveyed
BLEND_M = 50.0
# Least depth by distance from shore. Water hides the bed from about 10 m; a laden freighter draws up to 16 m.
SHELF_M = (0, 90, 150, 250, 350, 500, 800, 1500, 3000)
SHELF_DEPTH = (0, 2.6, 7, 14, 19, 24, 29, 34, 38)
# Deeper than this the real bed (343 m in the strait) is squeezed towards DEEPEST, so piers and bounds stay sane.
SQUEEZE_FROM, DEEPEST = 40.0, 60.0

WORLD8 = g.Grid(-40_000.0, 8.0, 10_001)


def depths(layer, sea_y):
    """Metres below the sea, negative on land."""
    return sea_y - (layer["off"] + layer["raw"].astype(np.float32) * np.float32(layer["scale"]))


def open_sea(depth, rivers):
    """The one connected sea, without river mouths."""
    wet = (depth > 0).astype(np.uint8)
    for r in rivers:
        p = np.round(WORLD8.index(r["pts"][:, :2])).astype(np.int32)
        width = int(np.ceil(r["pts"][:, 3].max() / WORLD8.spacing)) + 2
        cv2.polylines(wet, [p.reshape(-1, 1, 2)], False, 0, width)
    _, labels, stats, _ = cv2.connectedComponentsWithStats(wet, connectivity=4)
    return labels == 1 + stats[1:, cv2.CC_STAT_AREA].argmax()


def reshape(depth, shore, grid):
    """New depth in the open sea, `shore` metres from land."""
    bend = 1 + 0.16 * g.value_noise(grid, 900, 81) + 0.08 * g.value_noise(grid, 260, 82)
    shelf = np.interp(shore * bend, SHELF_M, SHELF_DEPTH).astype(np.float32)
    gap = depth - shelf
    out = shelf + 0.5 * (gap + np.sqrt(gap * gap + 4.0))
    room = DEEPEST - SQUEEZE_FROM
    out = np.where(out > SQUEEZE_FROM, DEEPEST - room * np.exp(-(out - SQUEEZE_FROM) / room), out)
    change = cv2.GaussianBlur((out - depth) * (shore > KEEP_M), (0, 0), 24 / grid.spacing)
    return depth + change * g.smoothstep(KEEP_M, KEEP_M + BLEND_M, shore)


def encode(payload, layer, depth, cells, sea_y):
    """The layer's payload with only `cells` rewritten."""
    raw = layer["raw"].copy()
    raw[cells] = np.round((sea_y - depth[cells] - layer["off"]) / layer["scale"]).astype("<u2")
    return payload[: struct.calcsize("<fffIIff")] + raw.tobytes()


def treat(source, target):
    m = csmap.read(source)
    sections = csmap.sections(source)
    near, wide, sea_y = m["HGT0"], m["HGT1"], m["sea"]
    near_depth, wide_depth = depths(near, sea_y), depths(wide, sea_y)

    # One shore distance for both layers, so they agree: 8 m detail where there is any.
    depth = g.resample(wide_depth, g.WORLD32, WORLD8)
    at = int(WORLD8.index(g.PLAY8.origin))
    inner = np.s_[at : at + g.PLAY8.side, at : at + g.PLAY8.side]
    depth[inner] = near_depth
    sea = open_sea(depth, m["RIVR"])
    shore = cv2.distanceTransform(sea.astype(np.uint8), cv2.DIST_L2, cv2.DIST_MASK_PRECISE) * WORLD8.spacing
    depth = reshape(depth, shore, WORLD8)

    cells = shore[inner] > KEEP_M
    sections["HGT0"] = encode(sections["HGT0"], near, depth[inner], cells, sea_y)
    # A coarse cell can be land where the fine ones are not.
    cells = (shore[::4, ::4] > KEEP_M) & (wide_depth > 0.5)
    sections["HGT1"] = encode(sections["HGT1"], wide, depth[::4, ::4], cells, sea_y)
    csmap.write(target, sea_y, list(sections.items()), csmap.MAP_ID + VERSION)


if __name__ == "__main__":
    treat(sys.argv[1], sys.argv[2])

"""Cuts river channels and road beds into a height grid."""
import numpy as np
from numba import njit

import grid as g

# An 8 m grid cannot hold a narrower trench, so beds are at least this wide either side.
MIN_RIVER_HALF = 7.0
MIN_ROAD_HALF = 5.8
ROAD_BED_DROP = 0.15


@njit(cache=True)
def nearest_lines(side, origin, spacing, pts, starts, half, value, extra, reach):
    """Per cell: distance beyond the nearest line's half width, that line's level there, and the
    lowest rounded bed of all lines covering the cell (`extra` is the depth at mid-channel)."""
    gap = np.full((side, side), np.float32(1e9))
    v0 = np.zeros((side, side), np.float32)
    bed = np.full((side, side), np.float32(1e9))
    for s in range(len(starts) - 1):
        for i in range(starts[s], starts[s + 1] - 1):
            ax, az, bx, bz = pts[i, 0], pts[i, 1], pts[i + 1, 0], pts[i + 1, 1]
            r = max(half[i], half[i + 1]) + reach
            c0 = max(0, int(np.ceil((min(ax, bx) - r - origin) / spacing)))
            c1 = min(side - 1, int(np.floor((max(ax, bx) + r - origin) / spacing)))
            r0 = max(0, int(np.ceil((min(az, bz) - r - origin) / spacing)))
            r1 = min(side - 1, int(np.floor((max(az, bz) + r - origin) / spacing)))
            dx, dz = bx - ax, bz - az
            l2 = max(dx * dx + dz * dz, 1e-9)
            for row in range(r0, r1 + 1):
                z = origin + row * spacing
                for col in range(c0, c1 + 1):
                    x = origin + col * spacing
                    t = min(1.0, max(0.0, ((x - ax) * dx + (z - az) * dz) / l2))
                    d = np.hypot(x - ax - t * dx, z - az - t * dz)
                    h = half[i] + t * (half[i + 1] - half[i])
                    if d < h:
                        y = value[i] + t * (value[i + 1] - value[i])
                        deep = extra[i] + t * (extra[i + 1] - extra[i])
                        bed[row, col] = min(bed[row, col], y - deep * (1 - 0.9 * (d / h) ** 4))
                    if d - h < gap[row, col] and d - h < reach:
                        gap[row, col] = d - h
                        v0[row, col] = value[i] + t * (value[i + 1] - value[i])
    return gap, v0, bed


def _pack(lines):
    starts = np.concatenate([[0], np.cumsum([len(p) for p in lines])]).astype(np.int64)
    return np.vstack(lines).astype(np.float64), starts


def rivers(z, grid, courses, open_water, min_half=MIN_RIVER_HALF):
    """Channels with a rounded bed below the water line and banks that always rise above it.

    Cells of `open_water` (sea and lakes) are only ever lowered, so mouths stay open.
    """
    pts, starts = _pack([c["pts"] for c in courses])
    half = np.maximum(pts[:, 3] / 2, min_half)
    gap, level, bed = nearest_lines(grid.side, grid.origin, grid.spacing, pts, starts, half,
                                          pts[:, 2], pts[:, 4], 36.0)
    out = np.maximum(gap, 0)
    bank_low = np.where(out < 12, level + 0.15 + 0.05 * out, -1e9)
    bank_high = level + 0.4 + 0.8 * out + 0.03 * out**2
    bank = np.minimum(z, bank_high)
    bank = np.where(open_water, np.minimum(z, bank), np.maximum(bank, bank_low))
    z[...] = np.where(gap < 0, np.minimum(z, bed), np.where(gap < 36, bank, z))


def roads(z, grid, records):
    """Level beds with cut and fill slopes. Bridges leave the ground alone."""
    lines = [r["pts"] for r in records if not r["bridge"]]
    pts, starts = _pack(lines)
    half = np.concatenate([np.full(len(r["pts"]), max(r["width"] / 2 + 1.0, MIN_ROAD_HALF))
                           for r in records if not r["bridge"]])
    xz = pts[:, [0, 2]]
    gap, level, _ = nearest_lines(grid.side, grid.origin, grid.spacing, xz, starts, half,
                                     pts[:, 1] - ROAD_BED_DROP, np.zeros(len(pts)), 60.0)
    out = np.maximum(gap, 0)
    z[...] = np.where(gap < 60, np.clip(z, level - 0.6 * out, level + 0.85 * out), z)

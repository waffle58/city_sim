"""Shared coordinate frame: world metres <-> source pixels <-> Web Mercator tiles."""
import math
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
SRC = REPO / "mapssources"
CACHE = Path(__file__).resolve().parent / "cache"
STEM = "48_236_-124_630_13_3900_3900_"

LAT, LON, ZOOM, SIDE_PX = 48.236, -124.630, 13, 3900
MPP = 156543.03392804097 * math.cos(math.radians(LAT)) / 2**ZOOM
SEA_Y = 500.0

WORLD_M = 80_000.0
PLAY_M = 40_000.0


def lonlat_to_global_px(lon, lat, zoom):
    n = 256 * 2**zoom
    x = (lon + 180.0) / 360.0 * n
    y = (1.0 - math.asinh(math.tan(math.radians(lat))) / math.pi) / 2.0 * n
    return x, y


# The supplied images sit this many pixels off their nominal centre. Measured by phase
# correlation of the heightmap against lidar; 0.02 px residual after the shift.
IMAGE_SHIFT_PX = (2.38, 2.20)
CX13, CY13 = (c + d for c, d in zip(lonlat_to_global_px(LON, LAT, 13), IMAGE_SHIFT_PX))


def world_to_global_px(x, z, zoom):
    """World metres to global pixel coordinates at a zoom (pixel edges on integers)."""
    s = 2.0 ** (zoom - 13)
    return (CX13 + x / MPP) * s, (CY13 + z / MPP) * s


def world_to_lonlat(x, z):
    gx, gy = world_to_global_px(x, z, 13)
    n = 256 * 2**13
    return gx / n * 360.0 - 180.0, math.degrees(math.atan(math.sinh(math.pi * (1 - 2 * gy / n))))


def lonlat_to_world(lon, lat):
    gx, gy = lonlat_to_global_px(lon, lat, 13)
    return (gx - CX13) * MPP, (gy - CY13) * MPP


def src_px_to_world(px, py):
    return (px - SIDE_PX / 2) * MPP, (py - SIDE_PX / 2) * MPP


MERC_RES13 = 156543.03392804097 / 2**13


def world_to_mercator(x, z):
    gx, gy = world_to_global_px(x, z, 13)
    half = 128 * 2**13 * MERC_RES13
    return gx * MERC_RES13 - half, half - gy * MERC_RES13

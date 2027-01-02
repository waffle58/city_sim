"""Second to last stage: natural grass plains in COLR, COL1 and MASK, and town streets out of ROAD.

Usage: python tools/mapbake/grassland.py IN.csmap OUT.csmap
IN must be a map this stage has not treated yet (bake.py runs it by itself). Every other section, heights
included, is copied byte for byte. Needs cache/worldcover (fetch.py) and mapssources/WashingtonLandCover.
"""
import math
import sys

import cv2
import numpy as np
import tifffile

import cover
import csmap
import frame as f
import grid as g

GAP = f.SRC / "WashingtonLandCover" / "gaplf2011lc_v30_wa.tif"
GAP_LEFT, GAP_TOP, GAP_CELL = -2_143_185.0, 3_177_285.0, 30.0
# GAP/LANDFIRE: headland grass, dunes, marshes, crops and pasture, logged land now in grass.
GAP_GRASS = (320, 381, 432, 455, 556, 557)
GAP_TOWN = (582, 583, 584)
WC_GRASS = (30, 40, 90)

# The game's own pick of the start area (docs/planning/start_area.json): it stays in the forest.
START = (6179.0, -12842.0)

# sRGB. Lush grows on wet flats, straw on dry rises, dune grass behind the beaches.
LUSH = np.float32([92, 101, 54])
MEADOW = np.float32([106, 110, 62])
STRAW = np.float32([122, 119, 74])
DUNE = np.float32([134, 130, 90])
FLOOR = (cover.FOREST_FLOOR + cover.FLOOR_MOSS) / 2

VERSION = 1  # map id of this stage; the shipped id is seafloor.VERSION
SMALLEST_MEADOW_M2 = 30_000
SMALLEST_CUT_M2 = 50_000


def noise(grid, wavelength, seed):
    """Smooth -1..1 noise fixed to the world, so that every grid sees the same pattern."""
    n = int(84_000 / wavelength) + 4
    lattice = np.random.default_rng(seed).uniform(-1, 1, (n, n)).astype(np.float32)
    k, t = grid.spacing / wavelength, (grid.origin + 42_000) / wavelength + 1
    return cv2.warpAffine(lattice, np.float64([[k, 0, t], [0, k, t]]), (grid.side, grid.side),
                          flags=cv2.INTER_CUBIC | cv2.WARP_INVERSE_MAP, borderMode=cv2.BORDER_REFLECT)


def blur(a, metres, grid):
    return cv2.GaussianBlur(np.asarray(a, np.float32), (0, 0), metres / grid.spacing)


def albers(lon, lat):
    """NAD83 / Conus Albers, the projection of the GAP raster."""
    e = math.sqrt(0.00669438002290)
    q = lambda s: (1 - e * e) * (s / (1 - e * e * s * s) - np.log((1 - e * s) / (1 + e * s)) / (2 * e))
    m = lambda p: math.cos(p) / math.sqrt(1 - (e * math.sin(p)) ** 2)
    p0, p1, p2 = map(math.radians, (23.0, 29.5, 45.5))
    n = (m(p1) ** 2 - m(p2) ** 2) / (q(math.sin(p2)) - q(math.sin(p1)))
    c = m(p1) ** 2 + n * q(math.sin(p1))
    rho = lambda s: 6_378_137.0 * np.sqrt(c - n * q(s)) / n
    turn, r = n * np.radians(lon + 96), rho(np.sin(np.radians(lat)))
    return r * np.sin(turn), rho(math.sin(p0)) - r * np.cos(turn)


def gap_cover(grid):
    a = tifffile.imread(GAP)
    xs = grid.coords()
    lon = np.array([f.world_to_lonlat(x, 0)[0] for x in xs])
    lat = np.array([f.world_to_lonlat(0, z)[1] for z in xs])
    x, y = albers(lon[None], lat[:, None])
    col, row = ((x - GAP_LEFT) / GAP_CELL).astype(int), ((GAP_TOP - y) / GAP_CELL).astype(int)
    return a[row.clip(0, a.shape[0] - 1), col.clip(0, a.shape[1] - 1)]


def draw(lines, grid, width_m=0.0):
    """Lines of (x, z) as 0/1, at least one sample wide."""
    out = np.zeros((grid.side, grid.side), np.uint8)
    for p in lines:
        cv2.polylines(out, [np.round(grid.index(p) * 16).astype(np.int32)], False, 1,
                      max(1, round(width_m / grid.spacing)), cv2.LINE_8, 4)
    return out


def away(mask, grid):
    return cv2.distanceTransform(1 - mask, cv2.DIST_L2, 5) * grid.spacing


def is_highway(road):
    return road["cls"] <= 1 or road["name"].startswith(("State Highway ", "State Route "))


def large(mask, smallest_m2, grid):
    """Drops the patches of a 0/1 mask that are smaller than an area."""
    _, label, stats, _ = cv2.connectedComponentsWithStats(mask.astype(np.uint8), connectivity=4)
    ok = stats[:, cv2.CC_STAT_AREA] * grid.spacing**2 >= smallest_m2
    ok[0] = False
    return ok[label]


def town_zone(roads, grid):
    """1 where streets stand as close as a town's blocks, 0 along single roads and forest tracks."""
    streets = draw([r["pts"][:, [0, 2]] for r in roads if r["cls"] in (4, 5)], grid)
    metres_per_m2 = blur(streets, 130, grid) / grid.spacing
    return g.smoothstep(0.0042, 0.0062, metres_per_m2)


def forest_roads(roads):
    """Every road but the streets of a town grid. Through roads, highways, rail and tracks stay."""
    zone = town_zone(roads, g.MASK)
    keep = []
    for r in roads:
        street = r["cls"] in (3, 4, 5) and not is_highway(r)
        inside = g.sample(zone, g.MASK, r["pts"][:, 0], r["pts"][:, 2]).mean()
        length = np.linalg.norm(np.diff(r["pts"][:, [0, 2]], axis=0), axis=1).sum()
        if not (street and inside > (0.5 if r["cls"] > 3 or length < 400 else 0.8)):
            keep.append(r)
    return keep


class Ground:
    """What the finished map says about one grid."""

    def __init__(self, m, grid, wide_view=None):
        self.grid = grid
        near = m["HGT0"]["off"] + m["HGT0"]["raw"].astype(np.float32) * m["HGT0"]["scale"] - m["sea"]
        wide = m["HGT1"]["off"] + m["HGT1"]["raw"].astype(np.float32) * m["HGT1"]["scale"] - m["sea"]
        play = np.abs(grid.coords()) < 20_500
        self.play = play[:, None] & play[None, :]
        self.z = np.where(self.play, g.resample(near, g.PLAY8, grid), g.resample(wide, g.WORLD32, grid))
        lakes = np.zeros((grid.side, grid.side), np.uint8)
        for lake in m["LAKE"]:
            cv2.fillPoly(lakes, [np.round(grid.index(r) * 16).astype(np.int32) for r in lake["rings"]], 1, cv2.LINE_8, 4)
        self.dry = blur((self.z > 1.2) & (lakes == 0), 12, grid)
        gz, gx = np.gradient(blur(self.z, 25, grid), grid.spacing)
        self.slope = np.hypot(gx, gz)
        gz, gx = np.gradient(blur(self.z, 110, grid), grid.spacing)
        self.lie = np.hypot(gx, gz)
        self.rise = blur(self.z, 30, grid) - blur(self.z, 250, grid)
        self.mask = g.resample(m["MASK"]["data"].astype(np.float32), g.MASK, grid) if grid != g.MASK \
            else m["MASK"]["data"].astype(np.float32)
        self.river = away(draw([r["pts"][:, :2] for r in m["RIVR"]], grid), grid)
        self.highway = away(draw([r["pts"][:, [0, 2]] for r in m["ROAD"] if is_highway(r)], grid), grid)
        self.town = town_zone(m["ROAD"], grid)
        self.sea = away((self.z < 0.3).astype(np.uint8) & (lakes == 0), grid)
        self.wc, self.gap = cover.land_cover(grid), gap_cover(grid)
        self.meadows()
        self.tidy(wide_view)

    def meadows(self):
        """Share of grass, 0..1, with edges that wander like a natural clearing's."""
        grid = self.grid
        known = np.isin(self.wc, WC_GRASS) | np.isin(self.gap, GAP_GRASS)
        # Ground the imagery shows open and gentle is old farmland or logged land: both go to grass.
        cleared = (self.mask[..., 0] < 70) & (self.mask[..., 3] < 60) & (self.mask[..., 2] < 90)
        source = np.maximum(known, cleared * (1 - g.smoothstep(0.16, 0.26, self.slope)))

        # Cut blocks and survey lines run straight: bend them before softening.
        rows, cols = np.mgrid[0 : grid.side, 0 : grid.side].astype(np.float32)
        bend = [(70 * noise(grid, 420, s) + 28 * noise(grid, 130, s + 1)) / grid.spacing for s in (41, 43)]
        source = cv2.remap(source.astype(np.float32), cols + bend[0], rows + bend[1], cv2.INTER_LINEAR)
        share = blur(source, 38, grid)

        # Invented plains on level ground, a few more of them within reach of the start.
        x = grid.coords()
        to_start = np.hypot(x[None, :] - START[0], x[:, None] - START[1])
        close = 1 - g.smoothstep(4_500, 8_000, to_start)
        level = 1 - g.smoothstep(0.05 + 0.07 * close, 0.10 + 0.09 * close, self.lie)
        spots = 0.62 * noise(grid, 1150, 47) + 0.38 * noise(grid, 380, 48)
        plains = level * g.smoothstep(0.34 - 0.06 * close, 0.50 - 0.06 * close, spots)
        plains *= g.smoothstep(110, 240, self.highway) * g.smoothstep(380, 620, to_start)
        share = np.maximum(share, 0.9 * plains)

        edge = 0.36 + 0.13 * noise(grid, 170, 51) + 0.07 * noise(grid, 60, 52)
        grass = g.smoothstep(edge - 0.07, edge + 0.07, share)
        grass *= 1 - g.smoothstep(0.30, 0.46, self.slope)
        town = self.town = np.maximum(self.town, blur(np.isin(self.gap, GAP_TOWN), 30, grid) * (self.town > 0))
        grass = np.maximum(grass, town * (1 - g.smoothstep(0.35, 0.5, self.slope)))
        beach = self.mask[..., 3] / 255 * np.where(town > 0.05, 1 - g.smoothstep(2.6, 4.2, self.z), 1)
        self.beach = beach
        self.grass = grass * g.smoothstep(0.35, 0.75, self.dry) * (1 - beach) * (1 - self.mask[..., 2] / 255)

    def tidy(self, wide_view):
        """Small scraps go: meadows back to forest, and so do crumbs of cut blocks and the town's yards on slopes.

        Decided once on the 80 km grid, so that the trees and both pictures agree."""
        grid = self.grid
        bare = (self.mask[..., 0] < 90) & (self.beach < 0.2) & (self.mask[..., 2] < 90) & (self.dry > 0.6)
        if wide_view is None:
            kept = cv2.dilate(large(self.grass > 0.5, SMALLEST_MEADOW_M2, grid).astype(np.uint8), np.ones((5, 5), np.uint8))
            kept = np.maximum(kept, self.town > 0.05)
            self.kept = blur(kept, 14, grid)
            cut = large(bare & (self.grass * self.kept < 0.5), SMALLEST_CUT_M2, grid).astype(np.uint8)
            self.cut = blur(cv2.dilate(cut, np.ones((3, 3), np.uint8)) * (self.town < 0.2), 14, grid)
        else:
            self.kept, self.cut = (g.resample(a, wide_view.grid, grid) for a in (wide_view.kept, wide_view.cut))
        self.grass *= np.clip(self.kept, 0, 1)
        away_from_water = g.smoothstep(18, 36, self.river) * g.smoothstep(30, 70, self.sea) * g.smoothstep(70, 110, self.highway)
        self.regrown = blur(bare, 12, grid) * (1 - self.grass) * (1 - np.clip(self.cut, 0, 1)) * away_from_water
        self.regrown *= (1 - self.beach) * (1 - self.mask[..., 2] / 255)

    def cover_mask(self):
        """Trees leave the grass, except groves, the banks of streams and a low fringe."""
        grid, out = self.grid, self.mask.copy()
        groves = g.smoothstep(0.50, 0.62, 0.6 * noise(grid, 210, 61) + 0.4 * noise(grid, 75, 62))
        banks = (1 - g.smoothstep(14, 34, self.river)) * g.smoothstep(-0.25, 0.15, noise(grid, 160, 63))
        wood = np.clip(np.maximum(groves * 0.85, banks * 0.8), 0, 1) * self.grass * g.smoothstep(40, 90, self.sea)
        old = np.maximum(out[..., 0] / 255, 0.85 * self.regrown)
        trees = old * (1 - self.grass) + np.minimum(wood, 0.85)
        young = 7 + 6 * (noise(grid, 90, 64) * 0.5 + 0.5)
        stand = np.maximum(out[..., 1] / 4, (young + 4) * g.smoothstep(0.1, 0.5, self.regrown))
        fringe = np.clip(blur(self.grass, 30, grid) * 1.6, 0, 1)
        stand = np.where(self.grass > 0.5, young * (wood > 0.04), stand * (1 - 0.45 * fringe))
        stand = np.where((trees > 0.04) & (stand < 2.5), young, stand)
        out[..., 0] = trees * 255
        out[..., 1] = np.where(trees > 0.04, stand * 4, 0)
        out[..., 3] = self.beach * 255
        return out.clip(0, 255).round().astype(np.uint8)

    def colour(self, rgb):
        grid = self.grid
        wet = np.clip(0.5 - self.rise / 9 - self.lie * 2.0 + 0.45 * noise(grid, 520, 71) + 0.2 * noise(grid, 110, 72), 0, 1)
        wet = np.maximum(wet, 0.8 * (1 - g.smoothstep(30, 120, self.river)))[..., None]
        tone = np.where(wet > 0.5, MEADOW + (LUSH - MEADOW) * (wet * 2 - 1), STRAW + (MEADOW - STRAW) * wet * 2)
        dune = ((1 - g.smoothstep(90, 320, self.sea)) * (1 - g.smoothstep(7, 14, self.z)))[..., None]
        tone = tone + (DUNE - tone) * dune * 0.8
        tone = tone * (1 + 0.06 * noise(grid, 47, 73) + 0.05 * noise(grid, 240, 74))[..., None]
        out = rgb.astype(np.float32)
        # Scrub reads teal in the aerial photo.
        green = (np.clip((out[..., 1] - out[..., 0]) / 8, 0, 1) * (1 - self.beach) * (self.dry > 0.6))[..., None]
        olive = np.dstack([np.maximum(out[..., 0], 0.94 * out[..., 1]), out[..., 1], np.minimum(out[..., 2], 0.62 * out[..., 1])])
        out = out + (olive - out) * green
        out = out + (FLOOR * (1 + 0.08 * noise(grid, 60, 75))[..., None] - out) * np.clip(self.regrown * 1.3, 0, 1)[..., None]
        out = out + (tone - out) * self.grass[..., None]
        return out.clip(12, 235).round().astype(np.uint8)


def treat(source, target):
    m = csmap.read(source)
    sections = csmap.sections(source)
    far = Ground(m, g.MASK)
    sections["COL1"] = csmap.raster(far.colour(m["COL1"]["data"]), g.MASK)
    sections["MASK"] = csmap.raster(far.cover_mask(), g.MASK)
    near = Ground(m, g.COLR, far)
    sections["COLR"] = csmap.raster(near.colour(m["COLR"]["data"]), g.COLR)
    del near
    roads = forest_roads(m["ROAD"])
    sections["ROAD"] = csmap.roads([dict(r, pts=r["pts"].astype(np.float64)) for r in roads], 0.0)
    km2 = (far.grass * far.play).sum() * (g.MASK.spacing / 1000) ** 2
    print(f"  grassland: {km2:.0f} km2 of the playable square, {len(m['ROAD']) - len(roads)} town streets removed")
    sea = m["sea"]
    # Saves keep a linked copy of their map by id, so a changed map needs its own.
    map_id = csmap.MAP_ID + VERSION
    del m, far
    csmap.write(target, sea, list(sections.items()), map_id)


if __name__ == "__main__":
    treat(sys.argv[1], sys.argv[2])

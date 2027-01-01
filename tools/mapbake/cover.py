"""Stage 4: ground colour (COLR, COL1) and the tree / rock / sand mask (MASK)."""
import cv2
import numpy as np
import tifffile

import frame as f
import grid as g
import hydro

WC_TREE, WC_BUILT, WC_BARE, WC_WATER = 10, 50, 60, 80

# sRGB of ground that imagery cannot show because trees or water hide it.
FOREST_FLOOR = np.float32([88, 84, 58])
FLOOR_MOSS = np.float32([74, 84, 46])
SAND = np.float32([172, 158, 132])
WET_ROCK = np.float32([104, 100, 92])
BED_SHALLOW = np.float32([128, 122, 98])
BED_DEEP = np.float32([52, 66, 68])
RIVER_GRAVEL = np.float32([116, 110, 94])
LAKE_MUD = np.float32([78, 74, 56])


def mosaic(kind, zoom):
    """Stitches cached tiles. Returns the image and the global pixel of its corner."""
    files = {tuple(map(int, p.stem.split("_"))): p for p in (f.CACHE / kind / str(zoom)).glob("*.jpg")}
    x0, y0 = min(k[0] for k in files), min(k[1] for k in files)
    x1, y1 = max(k[0] for k in files), max(k[1] for k in files)
    out = np.zeros(((y1 - y0 + 1) * 256, (x1 - x0 + 1) * 256, 3), np.uint8)
    for (x, y), p in files.items():
        raw = np.fromfile(p, np.uint8)
        tile = cv2.imdecode(raw, cv2.IMREAD_COLOR) if raw.size > 1500 else None
        if tile is not None:
            out[(y - y0) * 256 : (y - y0 + 1) * 256, (x - x0) * 256 : (x - x0 + 1) * 256] = tile[..., ::-1]
    return out, x0 * 256, y0 * 256


def tiles_on(kind, zoom, grid):
    img, ox, oy = mosaic(kind, zoom)
    k = 2.0 ** (zoom - 13)
    return g.from_image(img, k / f.MPP, f.CX13 * k - ox, f.CY13 * k - oy, grid).astype(np.float32)


def canopy_on(grid):
    parts = [np.load(p) for p in sorted((f.CACHE / "canopy").glob("*.npz"))]
    x0, y0 = min(int(p["gx14"]) for p in parts), min(int(p["gy14"]) for p in parts)
    x1 = max(int(p["gx14"]) + p["cover"].shape[1] for p in parts)
    y1 = max(int(p["gy14"]) + p["cover"].shape[0] for p in parts)
    out = []
    for key in ("cover", "height4"):
        img = np.zeros((y1 - y0, x1 - x0), np.uint8)
        for p in parts:
            r, c = int(p["gy14"]) - y0, int(p["gx14"]) - x0
            img[r : r + p[key].shape[0], c : c + p[key].shape[1]] = p[key]
        out.append(g.from_image(img.astype(np.float32), 2 / f.MPP, f.CX13 * 2 - x0, f.CY13 * 2 - y0, grid))
    return out[0] / 255, out[1] / 4


def land_cover(grid):
    """ESA WorldCover class per sample."""
    xs = grid.coords()
    lon = np.array([f.world_to_lonlat(x, 0)[0] for x in xs])
    lat = np.array([f.world_to_lonlat(0, z)[1] for z in xs])
    out = np.zeros((grid.side, grid.side), np.uint8)
    for name, south in (("N48W126", 48), ("N45W126", 45)):
        col = np.round((lon + 126) * 12000 - 0.5).astype(int)
        row = np.round((south + 3 - lat) * 12000 - 0.5).astype(int)
        ok = (row >= 0) & (row < 36000)
        if not ok.any():
            continue
        a = tifffile.imread(f.CACHE / "worldcover" / f"{name}.tif")
        out[ok] = a[row[ok]][:, col]
    return out


class Site:
    """Everything known about the ground on one grid."""

    def __init__(self, grid, z8, z32, terrain, rivers):
        self.grid = grid
        play = np.abs(grid.coords()) < 20_500
        self.play = play[:, None] & play[None, :]
        wide = g.resample(z32, g.WORLD32, grid)
        self.z = np.where(self.play, g.resample(z8, g.PLAY8, grid), wide)
        self.sd = np.where(self.play, g.resample(terrain["sd4"], g.PLAY4, grid),
                           g.resample(terrain["sd16"], g.WORLD16, grid))
        self.lake = hydro.lake_raster(terrain["lakes"], grid) > 0
        self.stream = np.zeros((grid.side, grid.side), np.uint8)
        for r in rivers:
            wide = r["pts"][:, 3].mean()
            if wide > 7:
                cv2.polylines(self.stream, [np.round(grid.index(r["pts"][:, :2])).astype(np.int32)], False, 1,
                              max(1, round(wide / grid.spacing)))
        gz, gx = np.gradient(cv2.GaussianBlur(self.z, (0, 0), 1.0), grid.spacing)
        n = 1 / np.sqrt(1 + gx * gx + gz * gz)
        self.nx, self.ny, self.nz = -gx * n, n, -gz * n
        self.slope = np.hypot(gx, gz)
        self.cls = land_cover(grid)
        self.cover, self.height = canopy_on(grid)
        self.image()
        self.stands()

    def image(self):
        """One even-lit image: USGS aerial over the US, Sentinel-2 mapped to its tones elsewhere."""
        aerial = tiles_on("naip", 13, self.grid)
        if self.grid.spacing < 12:
            sharp = tiles_on("naip", 14, self.grid)
            ok = cv2.erode((sharp.sum(2) > 24).astype(np.uint8), np.ones((9, 9), np.uint8))[..., None] > 0
            aerial = np.where(ok, sharp, aerial)
        have = cv2.erode((aerial.sum(2) > 24).astype(np.uint8), np.ones((9, 9), np.uint8)) > 0
        land = (self.sd > 30) & ~self.lake & (self.cls != WC_WATER)

        lum = aerial @ np.float32([0.3, 0.55, 0.15])
        pick = land & have & (self.cover > 0.8)
        x = np.column_stack([np.ones(pick.sum()), self.nx[pick], self.nz[pick]])[::17]
        a, b, c = np.linalg.lstsq(x, lum[pick][::17], rcond=None)[0]
        shade = np.clip((a + b * self.nx + c * self.nz) / a, 0.55, 1.6)
        print(f"  sunlight on slopes: x {b / a:+.2f}, z {c / a:+.2f}")
        aerial = aerial / np.where(land, shade, 1)[..., None]

        sat = tiles_on("sat", 13, self.grid)
        fill = np.zeros_like(aerial)
        sat_lum = sat @ np.float32([0.3, 0.55, 0.15])
        usual = cv2.GaussianBlur(np.minimum(sat_lum, 70), (0, 0), 12) + 8
        detail = np.clip((np.minimum(sat_lum, 90) + 8) / usual, 0.75, 1.3)
        for k in np.unique(self.cls[land]):
            here = land & have & (self.cls == k)
            tone = np.median(aerial[here], 0) if here.sum() > 400 else np.float32([60, 76, 56])
            fill[self.cls == k] = tone
        fill = cv2.GaussianBlur(fill, (0, 0), 1.2) * detail[..., None]
        w = cv2.GaussianBlur(have.astype(np.float32), (0, 0), 5)
        w = np.where(have, np.clip(w * 2 - 1, 0, 1), 0)[..., None]
        self.rgb = aerial * w + fill * (1 - w)
        self.land, self.have = land, have

    def stands(self):
        """Tree cover and stand height, from measured canopy brought up to date by the imagery."""
        r, gr, b = (cv2.GaussianBlur(self.rgb[..., i], (0, 0), 1.0) for i in range(3))
        lum = 0.3 * r + 0.55 * gr + 0.15 * b
        bare = g.smoothstep(-4, 10, r - gr) * g.smoothstep(62, 90, lum)
        pale = g.smoothstep(88, 118, lum)
        opened = np.clip(np.maximum(bare, pale), 0, 1) * self.have
        dark = (1 - g.smoothstep(56, 74, lum)) * self.have * self.land

        # The canopy survey predates the imagery in places: closed green ground there has regrown.
        green = g.smoothstep(2, 9, gr - r) * (1 - opened) * self.have * self.land
        young = green * (1 - g.smoothstep(78, 100, lum))
        cover = np.maximum(self.cover, np.maximum(dark * 0.92, young * 0.84))
        known = (self.cover > 0.5).astype(np.float32)
        around = cv2.GaussianBlur(self.height * known, (0, 0), 7) / np.maximum(cv2.GaussianBlur(known, (0, 0), 7), 0.05)
        guess = np.clip(around * (0.55 + 0.3 * dark), 4, 16) * (1 + 0.25 * g.value_noise(self.grid, 260, 31))
        height = np.where(self.cover > 0.35, self.height, np.maximum(self.height, guess))
        cover = np.where(self.have | (self.cover > 0), cover, np.where(self.cls == WC_TREE, 0.9, 0.0))
        cover = cover * (1 - 0.95 * opened)
        density = cv2.imread(str(f.SRC / f"{f.STEM}trees_density.png"), cv2.IMREAD_GRAYSCALE).astype(np.float32)
        density = g.source_image(density, self.grid) / 255
        framed = np.abs(self.grid.coords()) < f.SIDE_PX / 2 * f.MPP - 60
        framed = framed[:, None] & framed[None, :]
        cover *= np.where(framed, 0.45 + 0.55 * density, 1)

        # The height model saturates in old growth: 28 m there stands for trees over 50 m.
        height = height * (1 + 0.9 * g.smoothstep(14, 28, height))
        dry = g.smoothstep(4, 22, self.sd) * (1 - cv2.GaussianBlur(self.lake.astype(np.float32), (0, 0), 0.8))
        dry *= 1 - 0.9 * cv2.GaussianBlur(self.stream.astype(np.float32), (0, 0), 0.6)
        self.cover = np.clip(cover * dry, 0, 1)
        self.stand = np.where(self.cover > 0.04, np.clip(height, 2.5, 62), 0)
        self.opened = opened

        lum = self.rgb @ np.float32([0.3, 0.55, 0.15])
        beach = (self.sd > -60) & (self.sd < 150) & (self.z < 6.5) & (self.slope < 0.16)
        bright = np.maximum(g.smoothstep(70, 105, lum), self.cls == WC_BARE)
        bright = cv2.dilate(cv2.GaussianBlur(bright.astype(np.float32), (0, 0), 2), np.ones((5, 5), np.uint8))
        sand = beach * g.smoothstep(0.3, 0.6, bright) * (1 - g.smoothstep(90, 150, self.sd) * 0.6)
        sand = sand * (1 - g.smoothstep(0.25, 0.6, self.cover))
        self.sand = np.clip(cv2.GaussianBlur(sand.astype(np.float32), (0, 0), 0.9), 0, 1)
        shore = 1 - g.smoothstep(60, 160, np.abs(self.sd))
        cliff = np.maximum(g.smoothstep(0.55, 1.0, self.slope) * np.maximum(shore, 0.35),
                           shore * g.smoothstep(0.28, 0.55, self.slope))
        ledge = (np.abs(self.sd) < 70) * (self.z < 4) * (1 - self.sand) * 0.8
        high = g.smoothstep(700, 950, self.z) * (self.cls != WC_TREE)
        rock = np.maximum(np.maximum(cliff, ledge), high) * (1 - self.sand)
        self.rock = np.clip(rock * (1 - 0.75 * self.cover), 0, 1)

    def ground_colour(self):
        """What the ground looks like with trees, shadows, surf and water taken away."""
        grid = self.grid
        lum = self.rgb @ np.float32([0.3, 0.55, 0.15])
        wide = cv2.GaussianBlur(np.where(self.land, np.minimum(lum, 74), 58).astype(np.float32), (0, 0), 120 / grid.spacing)
        tone = np.clip((wide / 58) ** 0.35, 0.88, 1.16)
        patch = 0.5 + 0.5 * (0.6 * g.value_noise(grid, 420, 5) + 0.4 * g.value_noise(grid, 90, 6))
        green = g.smoothstep(4, 26, cv2.GaussianBlur(self.rgb[..., 1] - self.rgb[..., 0], (0, 0), 3))
        moss = np.clip(patch * 0.7 + green * 0.4, 0, 1)[..., None]
        floor = (FOREST_FLOOR * (1 - moss) + FLOOR_MOSS * moss) * tone[..., None]
        soft = cv2.GaussianBlur(self.rgb, (0, 0), 1.0)
        floor = 0.85 * floor + 0.15 * soft * np.clip(72 / np.maximum(soft @ np.float32([0.3, 0.55, 0.15]), 8), 0.6, 2.2)[..., None]

        # Open ground keeps its imagery, lifted where a neighbouring stand's shadow fell on it.
        open_mean = cv2.GaussianBlur(lum * self.opened, (0, 0), 5) / np.maximum(cv2.GaussianBlur(self.opened, (0, 0), 5), 0.05)
        lift = np.clip(0.82 * np.minimum(open_mean, 120) / np.maximum(lum, 20), 1, 1.8)
        open_rgb = np.minimum(self.rgb * np.where(self.opened > 0.05, lift, 1)[..., None], 205)
        dark_gap = np.clip(66 / np.maximum(open_rgb @ np.float32([0.3, 0.55, 0.15]), 10), 1, 2.5)[..., None]
        open_rgb = open_rgb * dark_gap
        trees = g.smoothstep(0.08, 0.6, cv2.GaussianBlur(self.cover, (0, 0), 1.2))[..., None]
        out = open_rgb * (1 - trees) + floor * trees

        grain = (1 + 0.05 * g.value_noise(grid, 45, 7))[..., None]
        out = out + (WET_ROCK * grain - out) * (self.rock * 0.75)[..., None]
        out = out + (SAND * grain - out) * (self.sand * 0.85)[..., None]
        surf = ((1 - g.smoothstep(15, 45, self.sd)) * (1 - self.sand) * 0.8)[..., None]
        out = out + (WET_ROCK * grain - out) * surf

        deep = g.smoothstep(0, 22, -self.z)[..., None]
        bed = (BED_SHALLOW * (1 - deep) + BED_DEEP * deep) * grain
        bed = bed + (SAND * 0.86 - bed) * (self.sand * (1 - deep[..., 0]))[..., None]
        sea = (1 - g.smoothstep(-14, 6, self.sd))[..., None]
        out = out + (bed - out) * sea
        mud = (self.lake | (self.cls == WC_WATER) & (self.sd > 80)) & (sea[..., 0] < 0.5)
        out = np.where(mud[..., None], LAKE_MUD * grain, out)
        gravel = cv2.GaussianBlur(self.stream.astype(np.float32), (0, 0), 0.7)[..., None] * (1 - sea)
        out = out + (RIVER_GRAVEL * grain - out) * np.clip(gravel * 1.3, 0, 1)
        out[..., 0] = np.where(sea[..., 0] < 0.5, np.maximum(out[..., 0], 0.8 * out[..., 1]), out[..., 0])
        # Skylight in shadows and wet slash reads blue in the aerial photo; bare ground is not.
        dry_blue = 0.9 * np.minimum(out[..., 0], out[..., 1])
        out[..., 2] = np.where(sea[..., 0] < 0.5, np.minimum(out[..., 2], dry_blue), out[..., 2])
        return np.clip(cv2.GaussianBlur(out, (0, 0), 0.45), 12, 235).astype(np.uint8)

    def mask(self):
        return np.dstack([self.cover * 255, self.stand * 4, self.rock * 255, self.sand * 255]).clip(0, 255).round().astype(np.uint8)


def bake(z8, z32, terrain, rivers):
    play = Site(g.COLR, z8, z32, terrain, rivers)
    colr = play.ground_colour()
    del play
    world = Site(g.MASK, z8, z32, terrain, rivers)
    return colr, world.ground_colour(), world.mask()

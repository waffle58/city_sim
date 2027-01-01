"""Stage 1: bare-earth heights above the game's sea, coast, sea bed and lakes.

The supplied 8-bit heightmap and the lidar describe the same ground (0.02 px registration
residual), so the lidar supplies every land height. The heightmap's own low-frequency tilt
of up to 180 m and its 2.2 m terraces are artefacts and are not carried over.
"""
import json

import cv2
import numpy as np
from numba import njit
from scipy import ndimage as nd
from skimage import graph, measure, morphology

import flow
import frame as f
import grid as g

# Mean tide stands about this far above the lidar's NAVD88 zero on this coast.
SEA_NAVD = 1.6

# Edge of the area without lidar (older contour-derived data), from the map's south edge round
# to its east edge, world metres. Traced by hand to about 100 m; heal_old_survey finds the seam.
OLD_SURVEY_EDGE = np.array(
    [(5560, 20600), (4901, 17878), (5248, 14708), (4834, 12228), (3750, 9050), (7180, 7744), (9969, 6955),
     (11500, 8750), (13843, 8984), (16792, 9183), (17297, 8234), (17240, 6632), (18580, 6180), (20040, 9347),
     (20248, 12194), (20430, 14474), (20600, 16000)], np.float64)


@njit(cache=True)
def relax(h, rows, cols, iterations):
    """Fills the listed cells with the smoothest surface through their surroundings."""
    for it in range(iterations):
        for k in range(len(rows)):
            r, c = rows[k], cols[k]
            v = 0.25 * (h[r - 1, c] + h[r + 1, c] + h[r, c - 1] + h[r, c + 1])
            h[r, c] += 1.7 * (v - h[r, c])


def gullies(a, zone, spacing):
    """Depth of small valleys for ground whose survey was too coarse to show them."""
    k = 2
    low = cv2.GaussianBlur(a, (0, 0), 1.5)[::k, ::k]
    # Roughened before routing so that threads wander instead of following the grid axes.
    wander = g.Grid(0.0, spacing * k, max(low.shape))
    for wave, amp, seed in ((150, 2.5, 21), (55, 1.6, 22), (24, 0.9, 23)):
        low = low + amp * g.value_noise(wander, wave, seed)[: low.shape[0], : low.shape[1]]
    cell = (spacing * k) ** 2
    recv, order = flow.flood_receivers(low, np.zeros(low.shape, np.bool_))
    recv = flow.steepest_receivers(low, recv, order, np.zeros(low.shape, np.bool_))
    area = flow.accumulate(recv, order, cell).reshape(low.shape)
    gz, gx = np.gradient(cv2.GaussianBlur(low, (0, 0), 4), spacing * k)
    steep = np.clip(np.hypot(gx, gz) / 0.3, 0, 1)
    cut = np.clip(1.5 * np.log2(np.maximum(area, 1) / 6000), 0, 7).astype(np.float32) * steep
    cut *= cv2.blur(zone.astype(np.float32), (9, 9))[::k, ::k]
    # A narrow thread widened into V-shaped sides.
    wide = cv2.GaussianBlur(cut, (0, 0), 1.0) * 1.1 + cv2.GaussianBlur(cut, (0, 0), 3.0) * 2.0
    return cv2.resize(wide, (a.shape[1], a.shape[0]), interpolation=cv2.INTER_LINEAR)


def heal_old_survey(h, grid):
    """Joins the contour-derived patch to the lidar without a step and removes its terraces.

    Returns the patch mask.
    """
    line = np.clip(np.round(grid.index(OLD_SURVEY_EDGE)), 0, grid.side - 1).astype(np.int32)
    m = 160
    win = (slice(line[:, 1].min() - m, grid.side), slice(line[:, 0].min() - m, grid.side))
    a = h[win].copy()
    line -= [win[1].start, win[0].start]

    # The seam is a crease where fine texture starts; follow it as a cheapest path.
    flat = cv2.blur((np.abs(a - cv2.blur(a, (3, 3))) < 0.006).astype(np.float32), (13, 13))
    edge = np.hypot(cv2.Sobel(flat, cv2.CV_32F, 1, 0), cv2.Sobel(flat, cv2.CV_32F, 0, 1))
    bump = np.abs(cv2.Laplacian(a, cv2.CV_32F))
    crease = np.minimum(bump / (cv2.GaussianBlur(bump, (0, 0), 5) + 0.05), 6)
    corridor = np.zeros(a.shape, np.uint8)
    cv2.polylines(corridor, [line], False, 1, 75)
    cost = np.where(corridor > 0, 1 / (0.05 + edge * 2 + crease * 0.25), 1e4)
    path, _ = graph.route_through_array(cost, line[0][::-1], line[-1][::-1], geometric=True)
    path = np.array(path)[:, ::-1]
    corner = [[a.shape[1] - 1, a.shape[0] - 1]]
    inside = np.zeros(a.shape, np.uint8)
    cv2.fillPoly(inside, [np.vstack([path, corner]).astype(np.int32)], 1)
    kernel = np.ones((11, 11), np.uint8)
    band_in = (inside > 0) & (cv2.erode(inside, kernel) == 0)
    band_out = (inside == 0) & (cv2.dilate(inside, kernel) > 0)
    old, new = (inside > 0) & ~band_in, (inside == 0) & ~band_out

    smooth = cv2.GaussianBlur(a, (0, 0), 3)
    gz, gx = np.gradient(smooth)
    dist, (ri, ci) = nd.distance_transform_edt(~new, return_indices=True)
    rr, cc = np.indices(a.shape, sparse=True)
    ring = old & (dist < 18)
    here = a + gx * (ci - cc) * 0.5 + gz * (ri - rr) * 0.5
    there = a[ri, ci] - gx[ri, ci] * (ci - cc) * 0.5 - gz[ri, ci] * (ri - rr) * 0.5
    step = np.where(ring, np.clip(there - here, -40, 40), 0).astype(np.float32)
    weight = cv2.GaussianBlur(ring.astype(np.float32), (0, 0), 10)
    field = cv2.GaussianBlur(step, (0, 0), 10) / np.maximum(weight, 1e-4)
    _, (rj, cj) = nd.distance_transform_edt(~ring, return_indices=True)
    field = cv2.GaussianBlur(field[rj, cj], (0, 0), 12)
    corrected = a + field * np.exp(-np.maximum(dist - 8, 0) / 90)

    base = cv2.GaussianBlur(corrected, (0, 0), 3.5)
    base += cv2.GaussianBlur(corrected - base, (0, 0), 3.5)
    sz, sx = np.gradient(cv2.GaussianBlur(corrected, (0, 0), 8), grid.spacing)
    steep = np.clip(np.hypot(sx, sz), 0, 0.7)
    relief = np.zeros_like(a)
    for wave, amp in ((180, 9.0), (85, 5.0), (40, 2.2)):
        n = g.value_noise(grid, wave, int(wave))[win]
        relief += amp * (0.5 - np.abs(n))
    fade = g.smoothstep(4, 60, dist)
    a = np.where(old, base + relief * steep * fade, a).astype(np.float32)
    a -= gullies(a, old, grid.spacing) * fade
    band = band_in | band_out
    band[[0, -1]] = band[:, [0, -1]] = False
    rows, cols = np.nonzero(band)
    a[band] = smooth[band]
    relax(a, rows, cols, 250)
    h[win] = a
    full = np.zeros(h.shape, np.uint8)
    full[win] = inside
    print("  old survey: %.0f km2, seam step median %.1f m" % (inside.sum() * grid.spacing**2 / 1e6, np.median(np.abs(step[ring]))))
    return full


def sea_mask(h, spacing):
    lo, hi = nd.minimum_filter(h, 3), nd.maximum_filter(h, 3)
    plate = (hi - lo < 0.02) & (h < 2.45)
    plate = nd.binary_dilation(plate, iterations=1) & (h < 2.5)
    labels, n = nd.label(h <= SEA_NAVD)
    size = np.bincount(labels.ravel())
    size[0] = 0
    sea = labels == size.argmax()
    # Survey tiles flattened the sea at different tide levels; take the big plates too.
    plates, n = nd.label(plate)
    size = np.bincount(plates.ravel()) * spacing**2
    size[0] = 0
    sea |= (size > 200_000)[plates]
    sea |= nd.binary_closing(sea, iterations=3) & (h < 2.45)
    # Drop specks left at survey tile edges, and holes too small to be rocks.
    lab, n = nd.label(~sea)
    area = np.bincount(lab.ravel())
    peak = nd.maximum(h, lab, np.arange(n + 1))
    speck = (area * spacing**2 < 150) | (peak < SEA_NAVD + 1.2)
    speck[0] = False
    sea |= speck[lab]
    return nd.binary_opening(sea, iterations=1) | (sea & (nd.uniform_filter(sea.astype(np.float32), 5) > 0.6))


def seabed_depth(grid, sd):
    """Positive depth below sea level, from surveyed bathymetry with a shelving shore."""
    raw = np.load(f.CACHE / "seabed.npy")
    deep = raw < -1.0
    sigma = 2.5
    num = cv2.GaussianBlur(np.where(deep, -raw, 0).astype(np.float32), (0, 0), sigma)
    den = cv2.GaussianBlur(deep.astype(np.float32), (0, 0), sigma)
    wide = cv2.GaussianBlur(np.where(deep, -raw, 0).astype(np.float32), (0, 0), 12) / np.maximum(
        cv2.GaussianBlur(deep.astype(np.float32), (0, 0), 12), 1e-3)
    depth = np.where(den > 0.15, num / np.maximum(den, 1e-3), wide)
    depth = g.resample(depth.astype(np.float32), g.WORLD16, grid, cv2.INTER_CUBIC)
    off = np.maximum(-sd, 0)
    shelf = np.where(off < 120, 0.028 * off, 3.36 + (off - 120) * 0.006)
    steepest = np.maximum(0.4 + 0.11 * off, shelf)
    depth = np.clip(depth, np.minimum(shelf, 14), steepest)
    wet = (sd < 0).astype(np.float32)
    sigma = 28 / grid.spacing
    soft = cv2.GaussianBlur((depth * wet).astype(np.float32), (0, 0), sigma) / np.maximum(cv2.GaussianBlur(wet, (0, 0), sigma), 1e-3)
    return np.minimum(soft, steepest)


def find_lakes(raw, h, sea, grid, min_area):
    """Hydro-flattened plates of the raw survey that NHD maps as standing water."""
    plate = (nd.maximum_filter(raw, 3) - nd.minimum_filter(raw, 3) < 0.02) & ~sea
    labels, n = nd.label(plate)
    area = np.bincount(labels.ravel()) * grid.spacing**2
    evidence = np.zeros(h.shape, np.uint8)
    names = []
    for feat in json.loads((f.CACHE / "nhd" / "waterbody.geojson").read_text())["features"]:
        props, geo = feat["properties"], feat["geometry"]
        if props["FTYPE"] not in (390, 436) or geo is None:
            continue
        polys = geo["coordinates"] if geo["type"] == "MultiPolygon" else [geo["coordinates"]]
        for poly in polys:
            ring = np.array([f.lonlat_to_world(*p[:2]) for p in poly[0]])
            pts = np.round(grid.index(ring)).astype(np.int32)
            cv2.fillPoly(evidence, [pts], 1)
            if props["GNIS_NAME"]:
                names.append((props["GNIS_NAME"], ring.mean(0), ring.min(0), ring.max(0)))
    hit = nd.sum(evidence, labels, np.arange(n + 1)) * grid.spacing**2
    lakes = []
    slices = nd.find_objects(labels)
    for i in np.flatnonzero((area >= min_area) & (hit > 0.35 * area)):
        if i == 0:
            continue
        rs, cs = slices[i - 1]
        pad = 6
        r0, c0 = max(rs.start - pad, 0), max(cs.start - pad, 0)
        win = (slice(r0, rs.stop + pad), slice(c0, cs.stop + pad))
        own = labels[win] == i
        body = nd.binary_dilation(own, iterations=1)
        body = nd.binary_opening(body, iterations=1) & body
        part, count = nd.label(body)
        if count == 0:
            continue
        body = part == (np.bincount(part.ravel())[1:].argmax() + 1)
        body = morphology.remove_small_holes(body, int(300 / grid.spacing**2) + 1)
        cx = grid.origin + (c0 + np.nonzero(body)[1].mean()) * grid.spacing
        cz = grid.origin + (r0 + np.nonzero(body)[0].mean()) * grid.spacing
        name = next((nm for nm, _, lo, hi in names if lo[0] <= cx <= hi[0] and lo[1] <= cz <= hi[1]), "")
        lakes.append(dict(name=name, surface=float(np.median(h[win][own])) - SEA_NAVD, mask=body, row=r0, col=c0,
                          area=float(body.sum()) * grid.spacing**2))
    for lake in lakes:
        if lake["name"] and lake["area"] < max(l["area"] for l in lakes if l["name"] == lake["name"]):
            lake["name"] = ""
    return lakes


def lake_rings(lake, grid):
    """Smooth shore polygon and islands in world metres, largest ring first."""
    soft = cv2.GaussianBlur(np.pad(lake["mask"], 3).astype(np.float32), (0, 0), 1.6)
    rings = []
    for c in measure.find_contours(soft, 0.5):
        if len(c) < 12 or not np.allclose(c[0], c[-1]):
            continue
        x = grid.origin + (c[:-1, 1] - 3 + lake["col"]) * grid.spacing
        z = grid.origin + (c[:-1, 0] - 3 + lake["row"]) * grid.spacing
        p = np.stack([x, z], 1)
        seg = np.linalg.norm(np.diff(p, axis=0, append=p[:1]), axis=1)
        length = seg.sum()
        m = max(8, int(length / 9))
        t = np.concatenate([[0], np.cumsum(seg)])
        q = np.arange(m) * length / m
        closed = np.vstack([p, p[:1]])
        p = np.stack([np.interp(q, t, closed[:, 0]), np.interp(q, t, closed[:, 1])], 1)
        a = 0.5 * np.sum(p[:, 0] * np.roll(p[:, 1], -1) - p[:, 1] * np.roll(p[:, 0], -1))
        if abs(a) > 250:
            rings.append((abs(a), p))
    rings.sort(key=lambda r: -r[0])
    return [p for _, p in rings]


def lake_depth(area):
    return float(np.clip(0.0125 * np.sqrt(area), 1.8, 60))


def carve_lakes(z, grid, lakes, source):
    """Beds below each lake and a gentle rise away from its shore."""
    for lake in lakes:
        pad = 12
        s = source.spacing / grid.spacing
        rows, cols = lake["mask"].shape
        x0 = source.origin + lake["col"] * source.spacing
        z0 = source.origin + lake["row"] * source.spacing
        c0 = int(np.floor(grid.index(x0))) - pad
        r0 = int(np.floor(grid.index(z0))) - pad
        w, h = int(cols * s) + 2 * pad + 2, int(rows * s) + 2 * pad + 2
        padded = np.pad(lake["mask"], int(pad / s) + 6)
        signed = g.signed_distance(padded, source.spacing)
        m = np.float64([[1 / s, 0, (grid.origin + c0 * grid.spacing - x0) / source.spacing + int(pad / s) + 6],
                        [0, 1 / s, (grid.origin + r0 * grid.spacing - z0) / source.spacing + int(pad / s) + 6]])
        sd = cv2.warpAffine(signed, m, (w, h), flags=cv2.INTER_LINEAR | cv2.WARP_INVERSE_MAP,
                            borderMode=cv2.BORDER_CONSTANT, borderValue=1e4)
        rr = slice(max(r0, 0), min(r0 + h, grid.side))
        cc = slice(max(c0, 0), min(c0 + w, grid.side))
        if rr.start >= rr.stop or cc.start >= cc.stop:
            continue
        sd = sd[rr.start - r0 : rr.stop - r0, cc.start - c0 : cc.stop - c0]
        surf, deep = lake["surface"], lake_depth(lake["area"])
        inside = np.maximum(-sd, 0)
        bed = surf - np.minimum(0.09 * inside, deep * (1 - np.exp(-inside / (deep * 7))) + 0.02 * np.minimum(inside, 10))
        shore = surf + np.minimum(0.06 * np.maximum(sd, 0), 0.5)
        t = z[rr, cc]
        near = sd < 24
        z[rr, cc] = np.where(sd < 0, np.minimum(bed, surf - 0.02), np.where(near, np.maximum(t, shore), t))
        lake["max_depth"] = deep


def shore_heights(h, sea, grid):
    """Land above, and a shelving bed below, one clean shoreline at height zero."""
    sd = g.signed_distance(sea, grid.spacing)
    land = np.maximum(h - SEA_NAVD, 0.05 + np.minimum(0.035 * np.maximum(sd, 0), 0.6))
    return np.where(sd > 0, land, -seabed_depth(grid, sd) - 0.05).astype(np.float32), sd


def bake():
    play = np.load(f.CACHE / "lidar_play.npy")
    raw = play.copy()
    old = heal_old_survey(play, g.PLAY4)
    sea = sea_mask(play, g.PLAY4.spacing)
    lakes = find_lakes(raw, play, sea, g.PLAY4, 3000)
    z4, sd4 = shore_heights(play, sea, g.PLAY4)
    z8 = g.resample(z4, g.PLAY4, g.PLAY8)
    carve_lakes(z8, g.PLAY8, lakes, g.PLAY4)
    for lake in lakes:
        lake["rings"] = lake_rings(lake, g.PLAY4)

    world = np.load(f.CACHE / "lidar_world.npy")
    sea16 = sea_mask(world, g.WORLD16.spacing)
    far = [l for l in find_lakes(world, world, sea16, g.WORLD16, 60_000)
           if max(abs(g.WORLD16.origin + (l["col"] + l["mask"].shape[1] / 2) * 16),
                  abs(g.WORLD16.origin + (l["row"] + l["mask"].shape[0] / 2) * 16)) > 20_512]
    z16, sd16 = shore_heights(world, sea16, g.WORLD16)
    carve_lakes(z16, g.WORLD16, far, g.WORLD16)
    for lake in far:
        lake["rings"] = lake_rings(lake, g.WORLD16)
    lakes = [l for l in lakes + far if l["rings"]]
    for l in lakes:
        l["max_depth"] = lake_depth(l["area"])
    print("  lakes:", len(lakes), [(l["name"], round(l["surface"], 1)) for l in sorted(lakes, key=lambda l: -l["area"])[:6]])
    return dict(z4=z4, z8=z8, z16=z16, sd4=sd4, sd16=sd16, lakes=lakes, old=old)

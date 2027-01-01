"""Stage 2: connected rivers and streams, traced down the lidar valleys."""
import json
from collections import Counter

import cv2
import numpy as np
from numba import njit
from scipy import ndimage as nd
from scipy.spatial import cKDTree

import flow
import frame as f
import grid as g
import splines

MAPPED_MIN_KM2 = 0.55
UNMAPPED_MIN_KM2 = 25.0
POINT_STEP = 12.0


@njit(cache=True)
def best_child(recv, order, keep, area):
    """For each kept cell the kept upstream neighbour with the largest catchment."""
    child = np.full(len(recv), -1, np.int32)
    for i in order:
        if keep[i] and recv[i] >= 0:
            j = recv[i]
            if child[j] < 0 or area[i] > area[child[j]]:
                child[j] = i
    return child


@njit(cache=True)
def extend_downstream(recv, order, keep, sink):
    """A kept cell keeps everything downstream of it."""
    for k in range(len(order) - 1, -1, -1):
        i = order[k]
        if keep[i] and recv[i] >= 0 and not sink[recv[i]]:
            keep[recv[i]] = True


def width_of(km2):
    return np.clip(2.1 * km2**0.47, 2.0, 46.0)


def depth_of(km2):
    return np.clip(0.32 * km2**0.27, 0.3, 2.2)


@njit(cache=True)
def best_offsets(cost, max_step):
    """Dynamic programme: one lateral offset per station, cheapest in total, shifting slowly."""
    n, m = cost.shape
    total = cost.copy()
    back = np.zeros((n, m), np.int16)
    for i in range(1, n):
        for j in range(m):
            lo, hi = max(0, j - max_step), min(m, j + max_step + 1)
            b = lo
            for k in range(lo, hi):
                if total[i - 1, k] + 0.05 * abs(k - j) < total[i - 1, b] + 0.05 * abs(b - j):
                    b = k
            total[i, j] += total[i - 1, b] + 0.05 * abs(b - j)
            back[i, j] = b
    out = np.empty(n, np.int64)
    out[-1] = np.argmin(total[-1])
    for i in range(n - 1, 0, -1):
        out[i - 1] = back[i, out[i]]
    return out


def snap_to_channel(p, z, grid, reach):
    """Moves a smoothed course sideways onto the lowest continuous line in the lidar."""
    for span, step in ((reach, 4.0), (reach * 0.4, 2.0)):
        t = np.gradient(splines.smooth_line(p, 3), axis=0)
        t /= np.maximum(np.linalg.norm(t, axis=1, keepdims=True), 1e-6)
        normal = np.stack([-t[:, 1], t[:, 0]], 1)
        offs = np.arange(-span, span + 0.1, step)
        x = p[:, :1] + normal[:, :1] * offs
        y = p[:, 1:] + normal[:, 1:] * offs
        h = g.sample(z, grid, x, y)
        cost = np.minimum(h - h.min(1, keepdims=True), 6) + 0.004 * np.abs(offs)
        pick = best_offsets(cost.astype(np.float64), 1)
        q = p + normal * offs[pick][:, None]
        q[[0, -1]] = p[[0, -1]]
        p = splines.smooth_line(q, 3)
    return p


def water_line(h, end_level):
    """Non-rising water surface through noisy channel heights, settling at `end_level`."""
    h = nd.median_filter(h, 5, mode="nearest") if len(h) > 5 else h.copy()
    h[-1] = end_level
    low = np.maximum(np.minimum.accumulate(h), end_level)
    if len(low) >= 7:
        soft = np.convolve(np.pad(low, 3, mode="edge"), np.ones(7) / 7, mode="valid")
        low = np.minimum(soft, low)
    low = np.maximum(np.minimum.accumulate(low), end_level)
    low[-1] = end_level
    return low


def rasterise(lines, grid):
    img = np.zeros((grid.side, grid.side), np.uint8)
    for p in lines:
        cv2.polylines(img, [np.round(grid.index(p)).astype(np.int32)], False, 1, 1)
    return img


def lake_raster(lakes, grid):
    """Lake number + 1 per cell, 0 on dry land. Islands stay dry."""
    img = np.zeros((grid.side, grid.side), np.int32)
    for i, lake in enumerate(lakes):
        cv2.fillPoly(img, [np.round(grid.index(r)).astype(np.int32) for r in lake["rings"]], i + 1)
    return img


def routing_surface(terrain, mapped, grid):
    """16 m surface holding the lowest lidar height of each block, with mapped streams cut in."""
    z = terrain["z16"].copy()
    low = cv2.erode(terrain["z4"], np.ones((5, 5), np.uint8))
    first = int(round((g.PLAY4.origin - grid.origin) / grid.spacing + 0.5))
    skip = int(round((grid.origin + first * grid.spacing - g.PLAY4.origin) / g.PLAY4.spacing))
    block = low[skip::4, skip::4]
    z[first : first + block.shape[0], first : first + block.shape[1]] = block
    cut = cv2.GaussianBlur(cv2.dilate(mapped, np.ones((2, 2), np.uint8)).astype(np.float32), (0, 0), 0.8)
    return z - 6 * cut


def courses(recv, order, keep, area, sink):
    """Kept cells as downstream-ordered cell paths, longest stem first. Yields (path, parent)."""
    child = best_child(recv, order, keep, area)
    ups = {}
    roots = []
    for i in np.flatnonzero(keep):
        j = recv[i]
        if j >= 0 and keep[j]:
            ups.setdefault(j, []).append(i)
        else:
            roots.append((i, -1))
    roots.sort(key=lambda r: -area[r[0]])
    out = []
    queue = roots
    while queue:
        start, parent = queue.pop(0)
        path = [start]
        while child[path[-1]] >= 0:
            path.append(child[path[-1]])
        me = len(out)
        for a, b in zip(path[:-1], path[1:]):
            queue += [(u, me) for u in ups[a] if u != b]
        path = path[::-1]
        if recv[start] >= 0:
            path.append(recv[start])
        out.append((np.array(path), parent))
    return out


def height_sampler(terrain):
    low = cv2.erode(terrain["z4"], np.ones((3, 3), np.uint8))

    def at(p):
        inside = np.abs(p).max(1) < 20_560
        return np.where(inside, g.sample(low, g.PLAY4, p[:, 0], p[:, 1]),
                        g.sample(terrain["z16"], g.WORLD16, p[:, 0], p[:, 1]))

    return at


def water_widths(p, formula, z):
    """Widths and centres read off the lidar where it shows the channel as a flat plate."""
    t = np.gradient(splines.smooth_line(p, 2), axis=0)
    t /= np.maximum(np.linalg.norm(t, axis=1, keepdims=True), 1e-6)
    normal = np.stack([-t[:, 1], t[:, 0]], 1)
    limit = np.minimum(2.6 * formula + 6, 75)
    here = g.sample(z, g.PLAY4, p[:, 0], p[:, 1])
    reach = []
    for side in (1, -1):
        open_ = np.ones(len(p), bool)
        far = np.zeros(len(p))
        for d in np.arange(2, 76, 2.0):
            q = p + normal * side * d
            h = g.sample(z, g.PLAY4, q[:, 0], q[:, 1])
            open_ &= (np.abs(h - here) < 0.12) & (d <= limit)
            far[open_] = d
        reach.append(far)
    left, right = (nd.gaussian_filter1d(nd.median_filter(r, 9, mode="nearest"), 4, mode="nearest") for r in reach)
    measured = np.minimum(left + right, limit)
    trust = np.clip(measured / np.maximum(formula, 1) - 0.6, 0, 1)
    shift = (left - right) / 2 * trust
    shift[[0, -1]] = 0
    return p + normal * shift[:, None], np.maximum(formula, measured * trust)


def nearest_on(points, q):
    """Closest position on a polyline, as a fractional vertex number."""
    a, b = points[:-1, :2], points[1:, :2]
    d = b - a
    t = np.clip(((q - a) * d).sum(1) / np.maximum((d * d).sum(1), 1e-9), 0, 1)
    k = np.argmin(((a + d * t[:, None] - q) ** 2).sum(1))
    return k + t[k]


def at_vertex(points, v):
    k = min(int(v), len(points) - 2)
    return points[k] + (points[k + 1] - points[k]) * (v - k)


def nhd_names():
    """Official names, for courses the supplied splines leave unnamed."""
    out = []
    for feat in json.loads((f.CACHE / "nhd" / "flowline.geojson").read_text())["features"]:
        name, geo = feat["properties"].get("GNIS_NAME"), feat["geometry"]
        if not name or geo is None:
            continue
        for part in geo["coordinates"] if geo["type"] == "MultiLineString" else [geo["coordinates"]]:
            if len(part) > 1:
                out.append(dict(name=name, pts=np.array([f.lonlat_to_world(*c[:2]) for c in part])))
    return out


def bake(terrain):
    grid = g.WORLD16
    water = [s for s in splines.load() if s["layer"] == "rivers" and s["kind"] != "ditch"]
    mapped = rasterise([s["pts"] for s in water], grid)
    names = [s for s in water if s["name"]]
    names += nhd_names()
    name_pts = [splines.resample_line(s["pts"], 25) for s in names]
    name_tree = cKDTree(np.vstack(name_pts))
    name_of = [s["name"] for s, p in zip(names, name_pts) for _ in p]

    lakes = terrain["lakes"]
    lake16 = lake_raster(lakes, grid)
    sink = (terrain["sd16"] < 0) | (terrain["z16"] < -0.04) & (lake16 == 0)
    surface = routing_surface(terrain, mapped, grid)
    recv, order = flow.flood_receivers(surface, sink)
    recv = flow.steepest_receivers(surface, recv, order, sink)
    area = flow.accumulate(recv, order, grid.spacing**2 / 1e6)
    xs = grid.coords()
    inside = (np.abs(xs)[None, :] < 20_500) & (np.abs(xs)[:, None] < 20_500)
    near_mapped = cv2.dilate(mapped, np.ones((3, 3), np.uint8)) > 0
    floor = np.where(inside, MAPPED_MIN_KM2, 8.0)
    a2 = area.reshape(sink.shape)
    keep = (((near_mapped & (a2 > floor)) | (a2 > UNMAPPED_MIN_KM2)) & ~sink).ravel()
    extend_downstream(recv, order, keep, sink.ravel())

    height = height_sampler(terrain)
    rivers, by_course = [], {}
    for number, (path, parent) in enumerate(courses(recv, order, keep, area, sink)):
        r, c = np.divmod(path, grid.side)
        p = np.stack([xs[c], xs[r]], 1)
        in_lake = lake16[r, c]
        pieces = []
        start = 0
        for k in range(1, len(path) + 1):
            if k == len(path) or (in_lake[k] > 0) != (in_lake[start] > 0):
                if in_lake[start] == 0:
                    pieces.append((max(start - 1, 0), min(k + 1, len(path))))
                start = k
        for s0, s1 in pieces:
            q = p[s0:s1]
            if len(q) < 4:
                continue
            km2 = area[path[s0:s1]].astype(np.float64)
            if s1 == len(path) and len(km2) > 1:
                km2[-1] = km2[-2]
            from_lake, to_lake = in_lake[s0], in_lake[s1 - 1]
            length = np.linalg.norm(np.diff(q, axis=0), axis=1).sum()
            joins = s1 == len(path) and parent in by_course and not to_lake
            if length < (500 if parent >= 0 else 350) and not from_lake:
                continue
            q = splines.smooth_line(q, 8)
            dense = splines.resample_line(np.column_stack([q, km2]), 10)
            xy = dense[:, :2]
            if np.abs(xy).max() < 20_400:
                xy = snap_to_channel(xy, terrain["z4"], g.PLAY4, 26)
            km2 = np.maximum.accumulate(dense[:, 2])
            if joins:
                host = by_course[parent]
                best = min(host, key=lambda i: np.min(((rivers[i]["pts"][:, :2] - xy[-1]) ** 2).sum(1)))
                hp = rivers[best]["pts"]
                v = nearest_on(hp, xy[-4] if len(xy) > 8 else xy[-1])
                target = at_vertex(hp, v)
                if np.hypot(*(target[:2] - xy[-1])) < 160:
                    xy = np.vstack([xy[:-3], target[:2]]) if len(xy) > 8 else np.vstack([xy[:-1], target[:2]])
                    km2 = km2[: len(xy)]
                end = target[2]
            elif to_lake:
                end = lakes[to_lake - 1]["surface"]
            else:
                end = 0.0 if s1 == len(path) and recv[path[-1]] < 0 and sink.ravel()[path[-1]] else None
            line = splines.resample_line(np.column_stack([xy, km2]), POINT_STEP)
            line[:, :2] = splines.smooth_line(line[:, :2], 2)
            line = splines.resample_line(line, POINT_STEP)
            if end == 0.0:
                # Stop just past the shoreline so the river surface does not lie on the sea's.
                near = np.abs(line[:, :2]).max(1) < 20_500
                off = np.where(near, g.sample(terrain["sd4"], g.PLAY4, line[:, 0], line[:, 1]),
                               g.sample(terrain["sd16"], g.WORLD16, line[:, 0], line[:, 1]))
                line = line[: max(4, int(np.argmax(off < -8)) + 1) if (off < -8).any() else len(line)]
            km2 = np.maximum(line[:, 2], 0.3)
            km2 = np.maximum.accumulate(nd.gaussian_filter1d(km2, 4, mode="nearest"))
            width = width_of(km2)
            if np.abs(line[:, :2]).max() < 20_400 and len(line) > 12:
                # Plates only mean water where there is lidar, on rivers and tidal reaches.
                trusted = (km2 > 12) & (g.sample(terrain["old"], g.PLAY4, line[:, 0], line[:, 1]) < 0.01)
                moved, measured = water_widths(line[:, :2], width, terrain["z4"])
                trusted = nd.gaussian_filter1d(trusted.astype(float), 3, mode="nearest")
                line[:, :2] += (moved - line[:, :2]) * trusted[:, None]
                width = width + (measured - width) * trusted
            h = height(line[:, :2])
            if from_lake:
                h[0] = lakes[from_lake - 1]["surface"]
                h = np.minimum(h, h[0])
            level = water_line(h, h.min() if end is None else end)
            fall = -np.gradient(nd.gaussian_filter1d(level, 3, mode="nearest"), POINT_STEP)
            depth = depth_of(km2)
            speed = np.clip(depth ** (2 / 3) * np.sqrt(np.maximum(fall, 1e-5)) / 0.05, 0.12, 3.5)
            d, k = name_tree.query(line[:, :2], distance_upper_bound=45)
            votes = Counter(name_of[j] for j in k[np.isfinite(d)])
            name, count = votes.most_common(1)[0] if votes else ("", 0)
            if count < 0.25 * len(line):
                name = ""
            rivers.append(dict(name=name, kind=0 if "River" in name or km2[-1] > 20 else 1,
                               pts=np.column_stack([line[:, :2], level, width, depth, speed])))
            by_course.setdefault(number, []).append(len(rivers) - 1)
    total = sum(len(r["pts"]) for r in rivers) * POINT_STEP / 1000
    print(f"  rivers: {len(rivers)} courses, {total:.0f} km")
    return rivers

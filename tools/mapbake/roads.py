"""Stage 3: supplied roads, smoothed, graded, and split where they bridge water."""
import cv2
import numpy as np
from numba import njit
from scipy import ndimage as nd
from scipy import sparse
from scipy.sparse.linalg import splu
from scipy.spatial import cKDTree

import carve
import grid as g
import splines

# class number: (width m, steepest grade, stiffness of the long profile)
CLASSES = {
    "trunk": (0, 11.0, 0.07, 60.0), "secondary": (1, 9.0, 0.08, 40.0), "secondary_link": (1, 7.0, 0.08, 20.0),
    "tertiary": (2, 7.5, 0.10, 25.0), "unclassified": (3, 6.0, 0.16, 8.0), "road": (3, 6.0, 0.16, 8.0),
    "residential": (4, 6.5, 0.12, 12.0), "service": (5, 4.5, 0.18, 5.0), "track": (6, 3.6, 0.20, 4.0),
    "rail": (7, 3.5, 0.03, 100.0),
}
STEP = 12.0
STEEPEST_SPUR = 0.30


def chains(source):
    """Joins ways end to end through two-way nodes of one class, and cuts at real junctions."""
    key = lambda p: (round(p[0], 1), round(p[1], 1))
    uses = {}
    for s in source:
        for i, p in enumerate(s["pts"]):
            uses[key(p)] = uses.get(key(p), 0) + (1 if i in (0, len(s["pts"]) - 1) else 2)
    edges = []
    for s in source:
        last = 0
        for i in range(1, len(s["pts"])):
            if i == len(s["pts"]) - 1 or uses[key(s["pts"][i])] > 2:
                edges.append(dict(s, pts=s["pts"][last : i + 1], flag=np.full(i - last, s["bridge"])))
                last = i
    at = {}
    for i, e in enumerate(edges):
        for p in (e["pts"][0], e["pts"][-1]):
            at.setdefault(key(p), []).append(i)
    used = np.zeros(len(edges), bool)

    def grow(e, i):
        while True:
            end = key(e["pts"][-1])
            other = [j for j in at[end] if j != i]
            if len(at[end]) != 2 or len(other) != 1 or used[other[0]] or edges[other[0]]["kind"] != e["kind"] \
                    or edges[other[0]]["name"] != e["name"]:
                return e
            j = other[0]
            n = edges[j]
            pts, flag = n["pts"], n["flag"]
            if key(pts[0]) != end:
                pts, flag = pts[::-1], flag[::-1]
            used[j] = True
            e = dict(e, pts=np.vstack([e["pts"], pts[1:]]), flag=np.concatenate([e["flag"], flag]),
                     name=e["name"] or n["name"])
            i = j

    out = []
    for i, e in enumerate(edges):
        if used[i]:
            continue
        used[i] = True
        e = grow(e, i)
        e = dict(e, pts=e["pts"][::-1], flag=e["flag"][::-1])
        out.append(grow(e, i))
    return out


class Water:
    """Nearest river to a point, and whether it stands in the sea or a lake."""

    def __init__(self, terrain, rivers, lake_mask4):
        self.pts = np.vstack([r["pts"] for r in rivers])
        self.dir = np.vstack([np.gradient(r["pts"][:, :2], axis=0) for r in rivers])
        self.dir /= np.maximum(np.linalg.norm(self.dir, axis=1, keepdims=True), 1e-9)
        self.tree = cKDTree(self.pts[:, :2])
        self.open = ((terrain["sd4"] < 0) | lake_mask4).astype(np.float32)

    def near(self, p):
        _, k = self.tree.query(p)
        rel = p - self.pts[k, :2]
        along = (rel * self.dir[k]).sum(1)
        side = rel - self.dir[k] * np.clip(along, -7, 7)[:, None]
        half = np.maximum(self.pts[k, 3] / 2, carve.MIN_RIVER_HALF)
        return np.linalg.norm(side, axis=1), side, half, self.pts[k, 2], self.dir[k]

    def in_open(self, p):
        return g.sample(self.open, g.PLAY4, p[:, 0], p[:, 1]) * (np.abs(p).max(1) < 20_590) > 0.5


@njit(cache=True)
def best_bench(h, slope, offs, step, grade):
    """Cheapest way along a road: level across, within grade, close to where it was drawn."""
    n, m = h.shape
    cost = np.full((n, m), 1e9)
    back = np.zeros((n, m), np.int16)
    mid = m // 2
    cost[0, mid] = 0
    for i in range(1, n):
        room = min(i, n - 1 - i) * 2
        for k in range(m):
            if abs(k - mid) > room:
                continue
            for j in range(max(0, k - 3), min(m, k + 4)):
                over = max(0.0, abs(h[i, k] - h[i - 1, j]) / step - grade)
                c = cost[i - 1, j] + 12 * over + 0.05 * (k - j) ** 2
                if c < cost[i, k]:
                    cost[i, k] = c
                    back[i, k] = j
            cost[i, k] += 3 * slope[i, k] + 0.012 * abs(offs[k])
    out = np.empty(n, np.int64)
    out[-1] = mid
    for i in range(n - 1, 0, -1):
        out[i - 1] = back[i, out[i]]
    return out


def find_bench(p, ground, slope, grade):
    """Shifts a drawn road up to 24 m sideways onto the bench the lidar shows for it."""
    step = 8.0
    p = splines.resample_line(p, step)
    if len(p) < 6 or np.abs(p).max() > 20_500:
        return p
    t = np.gradient(splines.smooth_line(p, 4), axis=0)
    t /= np.maximum(np.linalg.norm(t, axis=1, keepdims=True), 1e-9)
    normal = np.stack([-t[:, 1], t[:, 0]], 1)
    offs = np.arange(-24, 24.1, 2.0)
    x, z = p[:, :1] + normal[:, :1] * offs, p[:, 1:] + normal[:, 1:] * offs
    pick = best_bench(g.sample(ground, g.PLAY4, x, z), g.sample(slope, g.PLAY4, x, z), offs, step, grade * 0.8)
    return splines.smooth_line(p + normal * offs[pick][:, None], 4)


def keep_clear(p, width, water):
    """Shifts stretches that run along a river out of its channel."""
    for _ in range(3):
        d, side, half, _, heading = water.near(p)
        t = np.gradient(p, axis=0)
        t /= np.maximum(np.linalg.norm(t, axis=1, keepdims=True), 1e-9)
        want = half + width / 2 + 3.5
        beside = (np.abs((t * heading).sum(1)) > 0.72) & (d < want)
        beside[[0, -1]] = False
        if not beside.any():
            break
        normal = np.stack([-t[:, 1], t[:, 0]], 1)
        sign = np.sign((side * normal).sum(1))
        # One side per stretch, whichever most of it is already on.
        run = np.concatenate([[0], np.cumsum(np.diff(beside.astype(int)) != 0)])
        for r in np.unique(run[beside]):
            m = run == r
            sign[m] = 1 if sign[m].sum() >= 0 else -1
        have = (side * normal).sum(1)
        shift = np.where(beside, sign * want - have, 0)
        p = p + normal * np.clip(shift, -30, 30)[:, None]
        p = splines.smooth_line(p, 2)
    return p


@njit(cache=True)
def limit_grade(y, a, b, rise, floor, sweeps):
    for _ in range(sweeps):
        worst = 0.0
        for k in range(len(a)):
            d = y[b[k]] - y[a[k]]
            over = abs(d) - rise[k]
            if over > 0:
                worst = max(worst, over)
                s = 0.5 * over if d > 0 else -0.5 * over
                y[a[k]] += s
                y[b[k]] -= s
        for i in range(len(y)):
            if y[i] < floor[i]:
                y[i] = floor[i]
        if worst < 0.01:
            break


def bake(terrain, rivers, lake_mask4, lake_level):
    source = [s for s in splines.load() if s["layer"] in ("roads", "railways")]
    water = Water(terrain, rivers, lake_mask4)
    ground = cv2.GaussianBlur(terrain["z4"], (0, 0), 1.3)

    gz, gx = np.gradient(ground, g.PLAY4.spacing)
    slope = np.hypot(gx, gz)

    lines = []
    node_of, node_xy = {}, []
    a, b, rise, tri, stiff = [], [], [], [], []
    for e in chains(source):
        number, width, grade, stiffness = CLASSES[e["kind"]]
        pts = e["pts"]
        if np.linalg.norm(np.diff(pts, axis=0), axis=1).sum() < 15:
            continue
        flag = np.append(e["flag"], e["flag"][-1]).astype(float)
        fine = splines.resample_line(np.column_stack([pts, flag]), 4.0)
        xy = splines.smooth_line(fine[:, :2], 24 if number <= 2 else 10)
        if 2 <= number <= 6:
            bench = find_bench(xy, ground, slope, grade)
            share = np.linspace(0, 1, len(bench))
            fine = np.column_stack([bench, np.interp(share, np.linspace(0, 1, len(fine)), fine[:, 2])])
            xy = bench
        line = splines.resample_line(np.column_stack([xy, fine[:, 2]]), STEP)
        line[:, :2] = keep_clear(line[:, :2], width, water)
        n = len(line)
        ids = np.arange(len(node_xy), len(node_xy) + n)
        node_xy.extend(line[:, :2])
        for end in (0, -1):
            k = (round(pts[end][0], 1), round(pts[end][1], 1))
            ids[end] = node_of.setdefault(k, ids[end])
        seg = np.linalg.norm(np.diff(line[:, :2], axis=0), axis=1)
        # Logging spurs climb as steeply as the hill makes them, up to what a truck can manage.
        if number >= 3 and number != 7:
            ends = g.sample(ground, g.PLAY4, line[[0, -1], 0], line[[0, -1], 1])
            grade = float(np.clip(1.15 * abs(ends[1] - ends[0]) / seg.sum(), grade, STEEPEST_SPUR))
        a += list(ids[:-1]); b += list(ids[1:]); rise += list(seg * grade)
        tri += list(zip(ids[:-2], ids[1:-1], ids[2:])); stiff += [stiffness] * (n - 2)
        lines.append(dict(name=e["name"], cls=number, width=width, ids=ids, xy=line[:, :2], flag=line[:, 2] > 0.5))

    xy = np.array(node_xy)
    target = np.where(np.abs(xy).max(1) < 20_590, g.sample(ground, g.PLAY4, xy[:, 0], xy[:, 1]),
                      g.sample(terrain["z16"], g.WORLD16, xy[:, 0], xy[:, 1]))
    d, _, half, level, _ = water.near(xy)
    over_river = d < half + 3
    over_open = water.in_open(xy)
    open_level = np.where(g.sample(lake_level, g.PLAY4, xy[:, 0], xy[:, 1]) > 0,
                          g.sample(lake_level, g.PLAY4, xy[:, 0], xy[:, 1]), 0)
    floor = np.full(len(xy), 0.9)
    floor = np.where(d < half + 14, np.maximum(floor, level + 0.9), floor)
    floor = np.where(over_river, np.maximum(floor, level + np.where(half > 9, 2.4, 1.4)), floor)
    floor = np.where(over_open, np.maximum(floor, open_level + 1.8), floor)
    floor = np.minimum(floor, np.maximum(target + 12, 0.9))

    n = len(xy)
    tri, stiff = np.array(tri), np.array(stiff)
    rows = np.repeat(np.arange(len(tri)), 3)
    bend = sparse.csr_matrix((np.tile([1.0, -2.0, 1.0], len(tri)), (rows, tri.ravel())), (len(tri), n))
    smooth = bend.T @ sparse.diags(stiff) @ bend
    weight = np.where(over_river | over_open, 0.02, 1.0)
    want = np.maximum(target, floor)
    for _ in range(4):
        y = splu((smooth + sparse.diags(weight)).tocsc()).solve(weight * want)
        low = y < floor
        weight = np.where(low, 8.0, weight)
        want = np.where(low, floor + 0.1, want)
    a, b, rise = np.array(a), np.array(b), np.array(rise)
    limit_grade(y, a, b, rise * 0.97, floor, 4000)

    # Where a valley wall or a cut bank drops away under a deck, the bridge runs on to firm ground.
    out = np.maximum(d - half, 0)
    firm = np.where(out < 36, np.minimum(target, level + 0.4 + 0.8 * out + 0.03 * out**2), target)
    hanging = (y - firm > 1.3) & (out < 36)

    records = []
    for ln in lines:
        ids = ln["ids"]
        wet = over_river[ids] | over_open[ids] | ln["flag"]
        for _ in range(8):
            wet = wet | nd.binary_dilation(wet) & hanging[ids]
        wet = nd.binary_dilation(wet)
        pts = np.column_stack([ln["xy"][:, 0], y[ids], ln["xy"][:, 1]])
        seg = wet[:-1] & wet[1:]
        cuts = [0, *(np.flatnonzero(seg[1:] != seg[:-1]) + 1), len(seg)]
        for s0, s1 in zip(cuts[:-1], cuts[1:]):
            records.append(dict(name=ln["name"], cls=ln["cls"], width=ln["width"], bridge=bool(seg[s0]),
                                pts=pts[s0 : s1 + 1]))
    slope = np.abs(y[b] - y[a]) / np.maximum(np.hypot(*(xy[b] - xy[a]).T), 1e-6)
    print(f"  roads: {len(records)} records, {sum(r['bridge'] for r in records)} bridges, "
          f"{sum(len(r['pts']) - 1 for r in records) * STEP / 1000:.0f} km, steepest {slope.max():.2f}")
    return records

"""Re-reads a baked .csmap and checks it against docs/ARCHITECTURE.md and plain physics.

Usage: python tools/mapbake/validate.py [FILE]. Exits 1 if any check fails.
"""
import sys

import cv2
import numpy as np

import csmap
import frame as f
import roads

failures = []


def check(name, ok, detail):
    print(f"{'ok  ' if ok else 'FAIL'} {name}: {detail}")
    if not ok:
        failures.append(name)


def heights(m, tag):
    h = m[tag]
    return h["off"] + h["raw"].astype(np.float32) * np.float32(h["scale"])


def sampler(m, z, tag="HGT0"):
    h = m[tag]

    def at(x, zz):
        c = np.clip((np.asarray(x, np.float64) - h["ox"]) / h["spacing"], 0, z.shape[1] - 1.001)
        r = np.clip((np.asarray(zz, np.float64) - h["oz"]) / h["spacing"], 0, z.shape[0] - 1.001)
        ci, ri = c.astype(int), r.astype(int)
        u, v = c - ci, r - ri
        return (z[ri, ci] * (1 - u) * (1 - v) + z[ri, ci + 1] * u * (1 - v)
                + z[ri + 1, ci] * (1 - u) * v + z[ri + 1, ci + 1] * u * v)

    return at


def check_format(m):
    need = {"HGT0", "HGT1", "COLR", "MASK", "RIVR", "LAKE", "ROAD"}
    check("sections", need <= set(m), ", ".join(sorted(k for k in m if k.isupper())))
    check("sea level", m["sea"] == f.SEA_Y, m["sea"])
    for tag, spacing, half in (("HGT0", 8, 20_500), ("HGT1", 32, 40_000)):
        h = m[tag]
        far = h["ox"] + (h["raw"].shape[1] - 1) * h["spacing"]
        check(f"{tag} extent", h["spacing"] == spacing and h["ox"] <= -half and far >= half,
              f"{h['raw'].shape} every {h['spacing']} m, {h['ox']}..{far}, step {h['scale'] * 100:.1f} cm")
    for tag in ("COLR", "COL1", "MASK"):
        r = m[tag]
        size = r["spacing"] * r["data"].shape[0]
        check(f"{tag} extent", r["data"].shape[0] == 4096 and abs(r["ox"] * 2 + size) < 2 * r["spacing"] + 1,
              f"{r['data'].shape}, {size:.0f} m across")


def check_heights(m, z0, z1):
    check("HGT0 range", 100 < z0.min() and 900 < z0.max() < 1300, f"{z0.min():.1f}..{z0.max():.1f}")
    check("HGT1 range", 50 < z1.min() and 1400 < z1.max() < 1800, f"{z1.min():.1f}..{z1.max():.1f}")
    both = z0[64:-64:4, 64:-64:4]
    c0 = int(round((m["HGT0"]["ox"] + 64 * 8 - m["HGT1"]["ox"]) / 32))
    other = z1[c0 : c0 + both.shape[0], c0 : c0 + both.shape[1]]
    gap = np.abs(both - other)
    check("layers agree", np.percentile(gap, 99) < 12, f"HGT0 vs HGT1 median {np.median(gap):.2f} m, 99% {np.percentile(gap, 99):.1f} m")

    land = z0 > m["sea"] + 15
    step = np.abs(np.diff(z0, axis=1))[land[:, 1:]]
    flat = (step < 0.005).mean()
    bins = (np.arange(0, 120) * 3 + 0.5) * m["HGT0"]["scale"]
    hist = np.histogram(step, bins)[0].astype(float)
    smooth = np.convolve(hist, np.ones(5) / 5, "same")
    spike = (hist[4:-4] / np.maximum(smooth[4:-4], 1)).max()
    check("no terraces", flat < 0.03 and spike < 1.15, f"{flat:.1%} of land steps are flat, worst histogram spike {spike:.2f}x")
    frac = ((z0[land] - m["sea"]) % 2.19086) / 2.19086
    h = np.histogram(frac, 20)[0]
    check("no 8-bit levels", h.max() / h.mean() < 1.1, f"heights modulo the old 2.19 m step vary {h.max() / h.mean():.2f}x")
    # A seam lifts a whole row or column; a headland lifts only part of one.
    dry = np.where(land, z0, np.nan)
    rows, cols = (np.nan_to_num(np.nanquantile(np.abs(np.diff(dry, 2, axis=k)), 0.6, axis=1 - k)) for k in (0, 1))
    few = [np.isfinite(dry).sum(1 - k)[1:-1] < 400 for k in (0, 1)]
    rows[few[0]] = cols[few[1]] = 0
    worst = max((r / cv2.medianBlur(r.astype(np.float32).reshape(-1, 1), 5).ravel().clip(0.02)).max() for r in (rows, cols))
    check("no seams", worst < 2.0, f"worst row or column roughness {worst:.2f}x its neighbours")
    spikes = np.abs(z0 - cv2.medianBlur(z0, 5))
    check("no voids", spikes.max() < 90, f"largest departure from a 5x5 median {spikes.max():.1f} m")


def check_rivers(m, ground):
    rises = shallow = total = low_bank = bad_step = 0
    worst = 0.0
    ends = []
    lakes = [l["surface"] for l in m["LAKE"]]
    for r in m["RIVR"]:
        p = r["pts"].astype(np.float64)
        rises += int((np.diff(p[:, 2]) > 1e-3).sum())
        gap = np.hypot(np.diff(p[:, 0]), np.diff(p[:, 1]))
        bad_step += int(((gap < 5) | (gap > 25)).sum())
        ends.append(p[-1, 2])
        inside = np.abs(p[:, :2]).max(1) < 20_400
        if inside.sum() < 3:
            continue
        t = np.gradient(p[:, :2], axis=0)
        t /= np.maximum(np.linalg.norm(t, axis=1, keepdims=True), 1e-9)
        bed = ground(p[:, 0], p[:, 1])
        depth = (p[:, 2] - bed)[inside]
        shallow += int((depth < 0.05).sum())
        total += int(inside.sum())
        worst = min(worst, depth.min())
        away = np.maximum(p[:, 3] / 2, 7) + 12
        sides = [ground(p[:, 0] - s * t[:, 1] * away, p[:, 1] + s * t[:, 0] * away) for s in (-1, 1)]
        # A bank may be open water, so sea and lake mouths and confluences are excused.
        inner = inside.copy()
        inner[:6] = inner[-10:] = False
        low_bank += int(((np.minimum(*sides) < p[:, 2]) & inner & (p[:, 2] > m["sea"] + 0.3)).sum())
    check("rivers never rise", rises == 0, f"{rises} rising steps in {len(m['RIVR'])} courses")
    check("river point spacing", bad_step < 0.002 * total, f"{bad_step} gaps outside 5-25 m")
    check("rivers have depth", shallow < 0.01 * total, f"{shallow} of {total} points under 5 cm deep, worst {worst:.2f} m")
    check("rivers below banks", low_bank < 0.02 * total, f"{low_bank} of {total} points with a bank under water level")
    others = [r["pts"] for r in m["RIVR"]]
    loose = 0
    for i, r in enumerate(m["RIVR"]):
        x, z, y = r["pts"][-1, :3]
        if abs(y - m["sea"]) < 0.05 or any(abs(y - l) < 0.05 for l in lakes) or max(abs(x), abs(z)) > 39_500:
            continue
        near = min(np.abs(np.hypot(o[:, 0] - x, o[:, 1] - z)).min() for k, o in enumerate(others) if k != i)
        loose += near > 20
    check("rivers end in water", loose == 0, f"{loose} courses end away from sea, lake or another river")


def check_lakes(m, ground):
    bad_bed = bad_shore = 0
    for l in m["LAKE"]:
        ring = l["rings"][0]
        if np.abs(ring).max() > 20_400:
            continue
        cx, cz = ring.min(0), ring.max(0)
        gx, gz = np.meshgrid(np.linspace(cx[0], cz[0], 60), np.linspace(cx[1], cz[1], 60))
        pts = np.column_stack([gx.ravel(), gz.ravel()]).astype(np.float32)
        d = np.array([cv2.pointPolygonTest(ring.astype(np.float32).reshape(-1, 1, 2), (float(a), float(b)), True) for a, b in pts])
        for isle in l["rings"][1:]:
            e = np.array([cv2.pointPolygonTest(isle.astype(np.float32).reshape(-1, 1, 2), (float(a), float(b)), True) for a, b in pts])
            d = np.minimum(d, -e)
        deep = d > 14
        bad_bed += int((ground(pts[deep, 0], pts[deep, 1]) >= l["surface"] - 0.05).sum())
        t = np.roll(ring, -1, 0) - np.roll(ring, 1, 0)
        t /= np.maximum(np.linalg.norm(t, axis=1, keepdims=True), 1e-6)
        area = np.sum(ring[:, 0] * np.roll(ring[:, 1], -1) - ring[:, 1] * np.roll(ring[:, 0], -1))
        out = np.column_stack([t[:, 1], -t[:, 0]]) * np.sign(area)
        q = ring + out * 16
        outside = np.array([cv2.pointPolygonTest(ring.astype(np.float32).reshape(-1, 1, 2), (float(a), float(b)), False) < 0 for a, b in q])
        low = (ground(q[:, 0], q[:, 1]) < l["surface"] - 0.05) & outside
        bad_shore += int(low.sum())
    n = sum(len(l["rings"][0]) for l in m["LAKE"])
    check("lake beds below surface", bad_bed == 0, f"{bad_bed} bed samples at or above the surface, {len(m['LAKE'])} lakes")
    check("lake shores above surface", bad_shore < 0.02 * n, f"{bad_shore} of {n} shore points low (outlets excepted)")


def check_roads(m, ground):
    limit = {number: grade for number, _, grade, _ in roads.CLASSES.values()}
    steep = wrong = wet = total = far = 0
    gap = []
    worst = 0
    for r in m["ROAD"]:
        p = r["pts"].astype(np.float64)
        run = np.hypot(np.diff(p[:, 0]), np.diff(p[:, 2]))
        grade = np.abs(np.diff(p[:, 1])) / np.maximum(run, 1)
        worst = max(worst, grade.max())
        usual = limit[r["cls"]] * 1.1 + 0.005
        steep += int((grade > usual).sum())
        wrong += int((grade > (roads.STEEPEST_SPUR + 0.01 if r["cls"] in (3, 4, 5, 6) else usual)).sum())
        far += int((run > 25).sum())
        inside = np.abs(p[:, [0, 2]]).max(1) < 20_400
        g0 = ground(p[:, 0], p[:, 2])
        total += int(inside.sum())
        if not r["bridge"]:
            wet += int(((p[:, 1] < m["sea"] + 0.3) & inside).sum())
            gap.append((p[:, 1] - g0)[inside])
    gap = np.concatenate(gap)
    check("road grades", wrong == 0 and steep < 0.02 * total,
          f"{steep} of {total} spans steeper than usual for their class, {wrong} beyond any limit, steepest {worst:.1%}")
    check("road point spacing", far < 0.002 * total, f"{far} gaps over 25 m")
    check("roads above water", wet == 0, f"{wet} points under the sea off bridges")
    check("roads sit on the ground", (np.abs(gap) > 1.0).mean() < 0.01,
          f"median {np.median(gap):+.2f} m, {(np.abs(gap) > 1).mean():.2%} over 1 m, worst {np.abs(gap).max():.1f} m")
    river = np.vstack([r["pts"][:, :4] for r in m["RIVR"]])
    from scipy.spatial import cKDTree
    tree = cKDTree(river[:, :2])
    under = 0
    for r in m["ROAD"]:
        if r["bridge"]:
            continue
        p = r["pts"]
        d, k = tree.query(p[:, [0, 2]])
        under += int(((d < river[k, 3] / 2) & (p[:, 1] < river[k, 2] + 0.3)).sum())
    check("no road in a river", under == 0, f"{under} unbridged points in a channel below its water")


def check_colour(m):
    for tag in ("COLR", "COL1"):
        c = m[tag]["data"].reshape(-1, 3)[::7].astype(int)
        check(f"{tag} has no gaps", (c.sum(1) < 60).mean() < 0.0005, f"{(c.sum(1) < 60).mean():.3%} near black, mean {c.mean(0).round()}")
        check(f"{tag} land is not blue", ((c[:, 2] > c[:, 0] + 25) & (c[:, 2] > c[:, 1] + 8)).mean() < 0.0005,
              f"{((c[:, 2] > c[:, 0] + 25) & (c[:, 2] > c[:, 1] + 8)).mean():.3%}")
    k = m["MASK"]["data"]
    sp = m["MASK"]["spacing"]
    idx = (m["MASK"]["ox"] + np.arange(4096) * sp - m["HGT1"]["ox"]) / 32
    z = heights(m, "HGT1")[np.round(idx).astype(int).clip(0, 2500)][:, np.round(idx).astype(int).clip(0, 2500)]
    sea = z < m["sea"] - 3
    check("no trees at sea", (k[sea, 0] > 30).mean() < 0.0005, f"{(k[sea, 0] > 30).mean():.3%}")
    forest = k[..., 0] > 128
    h = k[forest, 1] / 4
    check("stand heights vary", np.percentile(h, 95) - np.percentile(h, 5) > 15,
          f"forest on {forest[~sea].mean():.0%} of land, height 5/50/95%: {np.percentile(h, [5, 50, 95])}")


def main():
    path = sys.argv[1] if len(sys.argv) > 1 else f.SRC / "presets" / "cape_flattery.csmap"
    m = csmap.read(path)
    z0, z1 = heights(m, "HGT0"), heights(m, "HGT1")
    ground = sampler(m, z0)
    check_format(m)
    check_heights(m, z0, z1)
    check_rivers(m, ground)
    check_lakes(m, ground)
    check_roads(m, ground)
    check_colour(m)
    print(f"{len(failures)} failed" if failures else "all checks passed")
    sys.exit(bool(failures))


if __name__ == "__main__":
    main()

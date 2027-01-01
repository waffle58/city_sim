"""The supplied road and water splines, placed from their longitude and latitude.

The CSV's pixel columns are 0.86 px off in z against the heightmap, so the GeoJSON copy of
the same splines is used. Its z values contain junk and are ignored.
"""
import json

import numpy as np

import frame as f


def load():
    feats = json.loads((f.SRC / f"{f.STEM}splines.geojson").read_text(encoding="utf-8"))["features"]
    out = []
    for feat in feats:
        p = feat["properties"]
        pts = np.array([f.lonlat_to_world(c[0], c[1]) for c in feat["geometry"]["coordinates"]])
        out.append(dict(layer=p["layer"], kind=p["kind"], name=p["name"] or "", width=float(p["width_m"]),
                        bridge=bool(p["bridge"]), pts=pts))
    return out


def resample_line(p, step, closed=False):
    """Equal spacing along a polyline, ends kept."""
    seg = np.linalg.norm(np.diff(p, axis=0), axis=1)
    t = np.concatenate([[0], np.cumsum(seg)])
    n = max(1, int(round(t[-1] / step)))
    q = np.linspace(0, t[-1], n + 1)
    return np.stack([np.interp(q, t, p[:, i]) for i in range(p.shape[1])], 1)


def smooth_line(p, passes):
    """Binomial smoothing that keeps both ends."""
    p = p.copy()
    for _ in range(passes):
        p[1:-1] = 0.25 * p[:-2] + 0.5 * p[1:-1] + 0.25 * p[2:]
    return p

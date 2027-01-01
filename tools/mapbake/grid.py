"""Regular sample grids in world metres and resampling between them."""
from dataclasses import dataclass

import cv2
import numpy as np

import frame as f


@dataclass(frozen=True)
class Grid:
    """Sample (row, col) sits at (origin + col * spacing, origin + row * spacing)."""

    origin: float
    spacing: float
    side: int

    def coords(self):
        return self.origin + np.arange(self.side) * self.spacing

    def index(self, v):
        return (np.asarray(v, np.float64) - self.origin) / self.spacing


PLAY8 = Grid(-20_512.0, 8.0, 5129)
WORLD32 = Grid(-40_000.0, 32.0, 2501)
PLAY4 = Grid(-20_600.0, 4.0, 10301)
WORLD16 = Grid(-40_960.0, 16.0, 5121)
COLR = Grid(-20_512.0 + 41_024 / 8192, 41_024 / 4096, 4096)
MASK = Grid(-40_000.0 + 80_000 / 8192, 80_000 / 4096, 4096)


def resample(a, src, dst, interp=cv2.INTER_LINEAR, border=cv2.BORDER_REPLICATE):
    """Samples `a` (on `src`) at the points of `dst`. Averages first when `dst` is coarser."""
    ratio = dst.spacing / src.spacing
    if ratio > 1.5 and interp != cv2.INTER_NEAREST:
        a = cv2.GaussianBlur(a, (0, 0), 0.42 * ratio)
    k = dst.spacing / src.spacing
    t = (dst.origin - src.origin) / src.spacing
    m = np.float64([[k, 0, t], [0, k, t]])
    return cv2.warpAffine(a, m, (dst.side, dst.side), flags=interp | cv2.WARP_INVERSE_MAP, borderMode=border)


def from_image(img, px_per_m, off_x, off_y, dst, interp=cv2.INTER_LINEAR, border=0):
    """Samples an image whose pixel edge 0 is at world -off/px_per_m, on `dst`."""
    k = px_per_m * dst.spacing
    if k > 1.5 and interp != cv2.INTER_NEAREST:
        img = cv2.GaussianBlur(img, (0, 0), 0.42 * k)
    m = np.float64([[k, 0, px_per_m * dst.origin + off_x - 0.5], [0, k, px_per_m * dst.origin + off_y - 0.5]])
    return cv2.warpAffine(img, m, (dst.side, dst.side), flags=interp | cv2.WARP_INVERSE_MAP,
                          borderMode=cv2.BORDER_CONSTANT, borderValue=border)


def source_image(img, dst, interp=cv2.INTER_LINEAR):
    """One of the supplied 3900 px images, sampled on `dst`."""
    return from_image(img, 1 / f.MPP, f.SIDE_PX / 2, f.SIDE_PX / 2, dst, interp)


def sample(a, g, x, z):
    """Bilinear lookup at world points."""
    c = np.clip(g.index(x), 0, g.side - 1.001)
    r = np.clip(g.index(z), 0, g.side - 1.001)
    ci, ri = c.astype(int), r.astype(int)
    u, v = c - ci, r - ri
    return (a[ri, ci] * (1 - u) * (1 - v) + a[ri, ci + 1] * u * (1 - v)
            + a[ri + 1, ci] * (1 - u) * v + a[ri + 1, ci + 1] * u * v)


def smoothstep(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def signed_distance(mask, spacing, soften_px=1.2):
    """Metres to the mask edge, positive outside, with stair-steps smoothed away."""
    m = mask.astype(np.uint8)
    out = cv2.distanceTransform(1 - m, cv2.DIST_L2, 5) - cv2.distanceTransform(m, cv2.DIST_L2, 5)
    out += np.where(m, 0.5, -0.5).astype(np.float32)
    return cv2.GaussianBlur(out, (0, 0), soften_px) * spacing


def value_noise(g, wavelength, seed):
    """Smooth noise in -1..1 on a grid."""
    n = int(g.side * g.spacing / wavelength) + 4
    lattice = np.random.default_rng(seed).uniform(-1, 1, (n, n)).astype(np.float32)
    k = g.spacing / wavelength
    return cv2.warpAffine(lattice, np.float64([[k, 0, 1], [0, k, 1]]), (g.side, g.side),
                          flags=cv2.INTER_CUBIC | cv2.WARP_INVERSE_MAP, borderMode=cv2.BORDER_REFLECT)

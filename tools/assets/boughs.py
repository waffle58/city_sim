"""Composes whole-branch foliage cards from scanned twigs and leaves, plus the bark layers.

usage: boughs.py <downloads dir> <BACKUP/resourcetemp/textures dir> <output dir> [layer...]
Writes foliage_<layer>_albedo.png (RGBA) and foliage_<layer>_normal.png (RG normal) for the
layers listed in LAYERS. Foliage layers hold a 2x2 grid of cards; each card grows from its bottom
centre towards its top edge. Bark layers tile.
"""
import sys

import cv2
import numpy as np

SIDE = 2048
CELL = SIDE // 2
LAYERS = ["spruce", "hemlock", "douglas", "alder", "young", "dead",
          "bark_spruce", "bark_hemlock", "bark_douglas", "bark_alder", "bark_snag"]

downloads, scans, out = sys.argv[1:4]


def split(function, image):
    """OpenCV resampling takes at most four channels, sprites have six."""
    return np.dstack([function(image[..., :4]), function(image[..., 4:])])


def blur(image, sigma):
    """Wide Gaussian blur computed at reduced size."""
    k = max(1, int(sigma / 5))
    small = cv2.resize(image, (image.shape[1] // k, image.shape[0] // k), interpolation=cv2.INTER_AREA)
    small = cv2.GaussianBlur(small, (0, 0), sigma / k)
    return cv2.resize(small, (image.shape[1], image.shape[0]), interpolation=cv2.INTER_LINEAR)


def read(path, flags=cv2.IMREAD_COLOR):
    image = cv2.imread(path, flags)
    if image is None:
        raise SystemExit("missing " + path)
    return image.astype(np.float32) / 255.0


def cut(color, alpha, normal, box):
    """Isolates the largest connected piece inside a box given in thousandths of the sheet."""
    h, w = alpha.shape
    x0, x1, y0, y1 = [int(v * s / 1000) for v, s in zip(box, (w, w, h, h))]
    a = alpha[y0:y1, x0:x1]
    count, labels, stats, _ = cv2.connectedComponentsWithStats((a > 0.3).astype(np.uint8))
    keep = labels == 1 + np.argmax(stats[1:, cv2.CC_STAT_AREA])
    a = a * cv2.dilate(keep.astype(np.float32), np.ones((5, 5)))
    return np.dstack([color[y0:y1, x0:x1] * a[..., None], a,
                      (normal[y0:y1, x0:x1, 2:0:-1] * 2 - 1) * a[..., None]])


def shrink(sprite, length):
    """Scales a premultiplied sprite to `length` px tall."""
    s = length / sprite.shape[0]
    size = (max(4, int(sprite.shape[1] * s)), max(4, int(length)))
    return split(lambda i: cv2.resize(i, size, interpolation=cv2.INTER_AREA), sprite)


class Card:
    def __init__(self, seed):
        self.rng = np.random.default_rng(seed)
        self.rgb = np.zeros((CELL, CELL, 3), np.float32)
        self.a = np.zeros((CELL, CELL), np.float32)
        self.n = np.zeros((CELL, CELL, 2), np.float32)

    def paste(self, sprite, base, angle, tint, lean=(0.0, 0.0), flip=False):
        """Puts a premultiplied sprite with its bottom centre at `base`, pointing along `angle` (0 = up)."""
        if flip:
            sprite = sprite[:, ::-1].copy()
            sprite[..., 4] *= -1
        h, w = sprite.shape[:2]
        c, s = np.cos(angle), np.sin(angle)
        m = np.array([[c, -s, base[0] - c * w / 2 + s * h], [s, c, base[1] - s * w / 2 - c * h]], np.float32)
        corners = np.array([[0, 0, 1], [w, 0, 1], [0, h, 1], [w, h, 1]]) @ m.T
        lo = np.floor(corners.min(0)).astype(int) - 1
        hi = np.ceil(corners.max(0)).astype(int) + 1
        lo, hi = np.maximum(lo, 0), np.minimum(hi, CELL)
        if (hi - lo < 2).any():
            return
        m[:, 2] -= lo
        size = tuple(int(v) for v in hi - lo)
        p = split(lambda i: cv2.warpAffine(i, m, size, flags=cv2.INTER_LINEAR), sprite)
        r = np.s_[lo[1]:hi[1], lo[0]:hi[0]]
        a = p[..., 3:4]
        self.rgb[r] = self.rgb[r] * (1 - a) + p[..., :3] * tint
        nx, ny = p[..., 4], p[..., 5]
        rotated = np.dstack([nx * c + ny * s, ny * c - nx * s])
        self.n[r] = self.n[r] * (1 - a) + rotated + a * np.array(lean, np.float32)
        self.a[r] = self.a[r] * (1 - a[..., 0]) + a[..., 0]

    def stem(self, points, width0, width1, color):
        pts = np.asarray(points, np.float32)
        n = len(pts) - 1
        for i in range(n):
            w = width0 + (width1 - width0) * i / n
            layer = np.zeros((CELL, CELL), np.float32)
            a, b = pts[i], pts[i + 1]
            lo = np.maximum(np.minimum(a, b) - 8, 0).astype(int)
            hi = np.minimum(np.maximum(a, b) + 8, CELL).astype(int)
            if (hi - lo < 1).any():
                continue
            r = np.s_[lo[1]:hi[1], lo[0]:hi[0]]
            sub = np.zeros((hi[1] - lo[1], hi[0] - lo[0]), np.uint8)
            cv2.line(sub, tuple(((a - lo) * 16).astype(int).tolist()), tuple(((b - lo) * 16).astype(int).tolist()),
                     255, max(1, int(round(w))), cv2.LINE_AA, 4)
            m = (sub / 255.0 * min(1, w + 0.3))[..., None]
            self.rgb[r] = self.rgb[r] * (1 - m) + np.array(color) * m * self.rng.uniform(0.8, 1.2)
            self.n[r] *= 1 - m
            self.a[r] = self.a[r] * (1 - m[..., 0]) + m[..., 0]


def curve(start, angle, length, bend, steps, rng, wobble=0.05):
    points, angles = [np.array(start, float)], [angle]
    for _ in range(steps):
        angle += bend / steps + rng.normal(0, wobble)
        points.append(points[-1] + length / steps * np.array([np.sin(angle), -np.cos(angle)]))
        angles.append(angle)
    return np.array(points), np.array(angles)


def conifer(seed, sprigs, spec, gaps=0.0, leader=False):
    """One bough: a main axis, laterals and sub-laterals, covered in sprigs from the shaded side up."""
    card = Card(seed)
    rng = card.rng
    length = CELL * 0.86
    axis, heading = curve((CELL / 2, CELL - 4), rng.normal(0, 0.04), length, rng.normal(0, 0.12), 24, rng, 0.02)
    twigs, stems = [], [(axis, 9 if not leader else 7, 1.5)]
    count = spec["laterals"]
    for i in range(count):
        t = 0.05 + 0.93 * (i + rng.uniform(-0.3, 0.3)) / count
        if rng.random() < gaps * (1 - 0.5 * t):
            continue
        k = np.clip(t, 0, 1) * 24
        j = int(min(k, 23))
        p = axis[j] + (axis[j + 1] - axis[j]) * (k - j)
        side = 1 if i % 2 else -1
        envelope = np.clip(t / 0.18, 0.35, 1) ** 0.7 * (1 - t) ** spec["taper"] + 0.05
        if leader:
            envelope = (1 - t) ** 0.9 * 0.8 + 0.05
        reach = CELL * spec["width"] * envelope * rng.uniform(0.72, 1.12)
        opening = spec["angle"] * (1 - 0.35 * t) * rng.uniform(0.85, 1.15)
        pts, ang = curve(p, heading[j] + side * opening, reach, -side * rng.uniform(0.1, 0.5), 10, rng, 0.04)
        stems.append((pts, 4.0, 1.0))
        spacing = spec["sprig"] * spec["spacing"]
        steps = max(1, int(reach / spacing))
        for s in range(steps + 1):
            u = s / max(steps, 1) * 10
            q = int(min(u, 9))
            at = pts[q] + (pts[q + 1] - pts[q]) * (u - q)
            tip = s / max(steps, 1)
            for hand in ((-1, 1) if s < steps else (0,)):
                twigs.append((at, ang[q] + hand * spec["sub_angle"] * rng.uniform(0.6, 1.25),
                              (1 - 0.35 * tip) * rng.uniform(0.75, 1.2), 0.25 * t + 0.75 * tip, side))
    for s in range(int(length / (spec["sprig"] * spec["spacing"]))):
        t = (s + 0.5) * spec["sprig"] * spec["spacing"] / length
        j = int(t * 23.9)
        twigs.append((axis[j], heading[j] + rng.choice([-1, 1]) * rng.uniform(0.2, 0.9), rng.uniform(0.7, 1.1), t, 0))
    twigs.append((axis[-2], heading[-1], 1.1, 1.0, 0))
    wood = np.array(spec["wood"])
    passes = spec["passes"]
    for layer in range(passes):
        depth = layer / max(passes - 1, 1)
        if layer == passes - 1:
            for pts, w0, w1 in stems:
                card.stem(pts, w0, w1, wood)
        for k in rng.permutation(len(twigs)):
            at, angle, size, tip, side = twigs[k]
            if layer < passes - 1 and rng.random() < 0.25:
                continue
            spread = (1 - depth) * spec["sprig"] * 0.35
            at = at + rng.normal(0, 1, 2) * spread
            sprite = sprigs[rng.integers(len(sprigs))]
            px = spec["sprig"] * size
            light = (0.42 + 0.58 * depth) * rng.uniform(0.82, 1.12)
            tint = np.array(spec["tint"]) * light
            tint = tint * (1 - spec["tips"] * tip ** 3) + np.array(spec["tip_tint"]) * light * spec["tips"] * tip ** 3
            a = angle + rng.normal(0, 0.16)
            tilt = rng.normal(0, 0.25, 2) + side * 0.15 * np.array([np.cos(a), -np.sin(a)])
            card.paste(shrink(sprite, px), at, a, tint, tilt, rng.random() < 0.5)
    return card


def broadleaf(seed, leaves, spec):
    """A leafy alder branch end: alternate twigs with leaves on both sides, seen from above."""
    card = Card(seed)
    rng = card.rng
    axis, heading = curve((CELL / 2, CELL - 4), rng.normal(0, 0.08), CELL * 0.86, rng.normal(0, 0.3), 24, rng, 0.05)
    card.stem(axis, 8, 2, spec["wood"])
    spots = []
    for i in range(spec["laterals"]):
        t = 0.08 + 0.9 * i / spec["laterals"]
        j = int(t * 23.9)
        side = 1 if i % 2 else -1
        reach = CELL * 0.47 * np.sin(np.pi * np.clip(t * 0.8 + 0.18, 0, 1)) ** 0.7 * rng.uniform(0.65, 1.1)
        pts, ang = curve(axis[j], heading[j] + side * rng.uniform(0.6, 1.15), reach, -side * rng.uniform(0, 0.6), 10, rng, 0.08)
        card.stem(pts, 4, 1, spec["wood"])
        for s in range(int(reach / 21)):
            u = min((s + 0.6) * 21 / reach, 0.999) * 10
            q = int(u)
            for hand in (-1, 1):
                spots.append((pts[q] + (pts[q + 1] - pts[q]) * (u - q), ang[q] + hand * rng.uniform(0.5, 1.5)))
    for j in range(2, 24):
        for hand in (-1, 1):
            spots.append((axis[j], heading[j] + hand * rng.uniform(0.3, 1.4)))
    for layer in range(3):
        for k in rng.permutation(len(spots)):
            if rng.random() < 0.3:
                continue
            at, angle = spots[k]
            light = (0.45 + 0.27 * layer) * rng.uniform(0.75, 1.2)
            warm = np.array([1.0 - 0.15 * rng.random(), 1.0, 1.0 + 0.2 * rng.random()])
            sprite = leaves[rng.integers(len(leaves))]
            squash = rng.uniform(0.55, 1.0)
            leaf = shrink(sprite, spec["leaf"] * rng.uniform(0.7, 1.15))
            size = (max(4, int(leaf.shape[1] * squash)), leaf.shape[0])
            leaf = split(lambda i: cv2.resize(i, size, interpolation=cv2.INTER_AREA), leaf)
            card.paste(leaf, at + rng.normal(0, 7, 2), angle, np.array(spec["tint"]) * warm * light, rng.normal(0, 0.38, 2))
    return card


def dead_branch(seed, wood, fineness):
    card = Card(seed)
    rng = card.rng

    def grow(start, angle, length, width, level):
        pts, ang = curve(start, angle, length, rng.normal(0, 0.5), 14, rng, 0.12)
        shade = np.array(wood) * rng.uniform(0.75, 1.15)
        if level < 3:
            for i in range(int(fineness * (1 if level else 1.6))):
                j = rng.integers(2, 14)
                grow(pts[j], ang[j] + rng.choice([-1, 1]) * rng.uniform(0.5, 1.2),
                     length * rng.uniform(0.25, 0.5), max(1.0, width * 0.45), level + 1)
        card.stem(pts, width, max(1.0, width * 0.3), shade)
    grow((CELL / 2, CELL - 4), 0.0, CELL * 0.9, 17, 0)
    return card


def finish(cards, name):
    rgb = np.zeros((SIDE, SIDE, 3), np.float32)
    alpha = np.zeros((SIDE, SIDE), np.float32)
    normal = np.zeros((SIDE, SIDE, 2), np.float32)
    for i, card in enumerate(cards):
        x, y = (i % 2) * CELL, (i // 2) * CELL
        a = card.a.copy()
        a[:3], a[:, :3], a[:, -3:] = 0, 0, 0
        # Colour bleed: fill transparent texels from ever wider neighbourhoods of opaque ones.
        weight = card.a[..., None]
        solid = card.rgb / np.maximum(weight, 1e-3)
        solid_n = card.n / np.maximum(weight, 1e-3)
        premul = np.dstack([card.rgb, card.n])
        fill = np.zeros_like(premul)
        have = np.zeros((CELL, CELL, 1), np.float32)
        for sigma in (2, 6, 20, 80, 300):
            b = split(lambda i: blur(i, sigma), premul)
            w = blur(card.a, sigma)[..., None]
            take = (1 - have) * np.clip(w * 20, 0, 1)
            fill += take * b / np.maximum(w, 1e-4)
            have += take
        keep = np.clip(weight * 2, 0, 1)
        r = np.s_[y:y + CELL, x:x + CELL]
        rgb[r] = solid * keep + fill[..., :3] * (1 - keep)
        normal[r] = solid_n * keep + fill[..., 3:] * (1 - keep)
        alpha[r] = a
    save(name, rgb, alpha, normal)
    print(name, "coverage", [round(float((c.a > 0.5).mean()), 3) for c in cards], flush=True)


def save(name, rgb, alpha, normal):
    rgba = np.dstack([np.clip(rgb, 0, 1), np.clip(alpha, 0, 1)])
    cv2.imwrite(f"{out}/foliage_{name}_albedo.png", (rgba * 255 + 0.5).astype(np.uint8), [cv2.IMWRITE_PNG_COMPRESSION, 2])
    length = np.sqrt(np.maximum((normal ** 2).sum(-1, keepdims=True), 1e-6))
    normal = normal * np.minimum(1, 0.9 / length)
    n = np.dstack([np.zeros_like(alpha), normal[..., 1] * 0.5 + 0.5, normal[..., 0] * 0.5 + 0.5])
    cv2.imwrite(f"{out}/foliage_{name}_normal.png", (n * 255 + 0.5).astype(np.uint8), [cv2.IMWRITE_PNG_COMPRESSION, 2])


def bark(name, asset, tint, saturation, contrast=1.0, mean=None):
    base = f"{downloads}/{asset}/{asset}_2K-JPG_"
    color, normal = read(base + "Color.jpg"), read(base + "NormalGL.jpg")
    h, w = color.shape[:2]
    if w < h:
        color, normal = np.hstack([color] * (h // w)), np.hstack([normal] * (h // w))
    color, normal = (cv2.resize(i, (SIDE, SIDE), interpolation=cv2.INTER_AREA) for i in (color, normal))
    # Remove broad light/dark blotches, which repeat visibly along a trunk.
    half = SIDE // 2
    wide = blur(cv2.copyMakeBorder(color, half, half, half, half, cv2.BORDER_WRAP), 160)[half:-half, half:-half]
    color = np.clip(color * (color.mean((0, 1)) / np.maximum(wide, 0.02)) ** 0.8, 0, 1)
    grey = color.mean(-1, keepdims=True)
    color = (grey + (color - grey) * saturation)
    color = (color - color.mean()) * contrast + (mean or color.mean())
    save(name, np.clip(color * np.array(tint), 0, 1), np.ones((SIDE, SIDE), np.float32), (normal[..., :0:-1] * 2 - 1))


def main():
    fir = [read(f"{scans}/fir_tree_01_twig_diff_4k.png"), read(f"{scans}/fir_tree_01_twig_alpha_4k.png", 0),
           read(f"{scans}/fir_tree_01_twig_nor_gl_4k.png")]
    boxes = [(188, 432, 42, 314), (536, 592, 96, 232), (650, 940, 38, 372), (386, 462, 288, 382),
             (491, 634, 258, 402), (303, 644, 398, 778), (633, 962, 450, 834)]
    # Sprites are pre-shrunk: the largest use is about 130 px.
    full = [shrink(cut(*fir, b), 260) for b in boxes]
    sprays = [read(f"{downloads}/LeafSet019/LeafSet019_2K-JPG_{n}.jpg", f) for n, f in (("Color", 1), ("Opacity", 0), ("NormalGL", 1))]
    fronds = []
    for box in [(270, 730, 55, 300), (60, 915, 300, 640), (30, 950, 630, 990)]:
        s = cut(*sprays, box)
        # The fronds lie with their base to the right; turn them base-down.
        s = np.rot90(s, -1).copy()
        s[..., 4], s[..., 5] = s[..., 5].copy(), -s[..., 4].copy()
        fronds.append(shrink(s, 260))
    leaf_maps = [read(f"{downloads}/LeafSet024/LeafSet024_2K-JPG_{n}.jpg", f) for n, f in (("Color", 1), ("Opacity", 0), ("NormalGL", 1))]
    leaves = [shrink(cut(*leaf_maps, (x, x + 333, y, y + 333)), 130) for y in (0, 333, 666) for x in (0, 333, 666)][:8]

    # Tints are BGR gains on the scans.
    spruce = dict(laterals=28, width=0.52, taper=0.55, angle=0.95, sub_angle=0.75, sprig=92, spacing=0.52, passes=3,
                  tint=(1.02, 0.98, 0.84), tips=0.5, tip_tint=(0.98, 1.2, 1.08), wood=(0.12, 0.15, 0.19))
    hemlock = dict(laterals=32, width=0.52, taper=0.5, angle=1.05, sub_angle=0.8, sprig=78, spacing=0.5, passes=3,
                   tint=(0.98, 1.0, 0.98), tips=0.55, tip_tint=(1.0, 1.3, 1.25), wood=(0.11, 0.15, 0.20))
    douglas = dict(laterals=24, width=0.52, taper=0.45, angle=0.85, sub_angle=0.65, sprig=100, spacing=0.5, passes=3,
                   tint=(1.05, 0.98, 0.90), tips=0.4, tip_tint=(1.0, 1.22, 1.1), wood=(0.11, 0.14, 0.18))
    young = dict(laterals=26, width=0.52, taper=0.6, angle=0.9, sub_angle=0.7, sprig=110, spacing=0.5, passes=3,
                 tint=(1.08, 1.08, 0.96), tips=0.7, tip_tint=(1.05, 1.4, 1.28), wood=(0.12, 0.16, 0.2))
    alder = dict(laterals=17, leaf=62, tint=(0.85, 0.74, 0.70), wood=(0.24, 0.27, 0.29))
    flat = [f * np.array([0.85, 0.9, 1.0, 1, 1, 1], np.float32) for f in fronds]

    def layer(name):
        if name == "spruce":
            finish([conifer(1, full, spruce), conifer(2, full, spruce, 0.12), conifer(3, full, spruce, 0.4), conifer(4, full, spruce, 0, True)], name)
        elif name == "hemlock":
            mix = flat + flat + full[2:3]
            finish([conifer(11, mix, hemlock), conifer(12, mix, hemlock, 0.12), conifer(13, mix, hemlock, 0.38), conifer(14, mix, hemlock, 0, True)], name)
        elif name == "douglas":
            finish([conifer(21, full, douglas, 0.05), conifer(22, full, douglas, 0.18), conifer(23, full, douglas, 0.45), conifer(24, full, douglas, 0, True)], name)
        elif name == "young":
            finish([conifer(31, full, young), conifer(32, full, young, 0.05), conifer(33, full, young, 0.2), conifer(34, full, young, 0, True)], name)
        elif name == "alder":
            finish([broadleaf(s, leaves, alder) for s in (41, 42, 43, 44)], name)
        elif name == "dead":
            finish([dead_branch(51, (0.34, 0.37, 0.39), 6), dead_branch(52, (0.30, 0.33, 0.36), 5),
                    dead_branch(53, (0.16, 0.19, 0.22), 7), dead_branch(54, (0.17, 0.21, 0.22), 9)], name)
        elif name == "bark_spruce":
            bark(name, "Bark004", (0.95, 0.98, 1.0), 0.6, 0.9, 0.30)
        elif name == "bark_hemlock":
            bark(name, "Bark014", (0.95, 0.98, 1.0), 0.45, 0.9, 0.24)
        elif name == "bark_douglas":
            bark(name, "Bark001", (0.78, 0.9, 1.0), 0.8, 0.8, 0.27)
        elif name == "bark_alder":
            bark(name, "Bark006", (0.95, 1.0, 1.0), 0.15, 0.9, 0.55)
        elif name == "bark_snag":
            bark(name, "Bark002", (0.97, 0.99, 1.0), 0.25, 1.0, 0.52)

    for name in sys.argv[4:] or LAYERS:
        layer(name)


if __name__ == "__main__":
    main()

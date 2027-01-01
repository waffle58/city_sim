"""Grass and flower cards of the meadow field (godot/world/vegetation/meadow.gd). Everything is drawn here.

usage: meadow.py <output dir>
Writes meadow_albedo.raw: layer 0 has 2 x 2 grass cards (turf, meadow, tall with seed heads, straw), coloured
around a mean of linear 0.25 so that the shader can tint them to the ground; layer 1 has 4 x 2 flowers in
their own colours: dandelion, dandelion clock, oxeye daisy, creeping buttercup, foxglove, fireweed,
pearly everlasting, seashore lupine.
"""
import os
import sys

import cv2
import numpy as np

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
import mips

SIDE, OVER = 1024, 3


class Card:
    """A cut-out drawn back to front at three times its size. Coordinates: x 0..1 of the width, y 0..1 up."""

    def __init__(self, seed, width, height):
        self.rng = np.random.default_rng(seed)
        self.w, self.h = width * OVER, height * OVER
        self.rgb = np.zeros((self.h, self.w, 3), np.float32)
        self.a = np.zeros((self.h, self.w), np.float32)

    def px(self, points):
        p = np.asarray(points, np.float32).reshape(-1, 2)
        return np.stack([p[:, 0] * self.w, (1 - p[:, 1]) * self.h], -1)

    def poly(self, pixels, color, lift=0.0):
        """Fills a shape; `lift` brightens it towards the top of the card."""
        mask = np.zeros((self.h, self.w), np.uint8)
        cv2.fillPoly(mask, [np.round(pixels * 16).astype(np.int32)], 1, cv2.LINE_8, 4)
        x0, y0 = np.clip(pixels.min(0).astype(int) - 1, 0, None)
        x1, y1 = pixels.max(0).astype(int) + 2
        r = np.s_[y0:y1, x0:x1]
        on = mask[r] > 0
        y = 1 - np.arange(self.h)[y0:y1, None] / self.h
        shade = np.broadcast_to(1 - lift + 2 * lift * y, on.shape)
        self.rgb[r][on] = (np.array(color, np.float32) * shade[..., None])[on]
        self.a[r][on] = 1

    def spine(self, x, top, lean, bend, n=14, y0=0.0):
        t = np.linspace(0, 1, n)
        return np.stack([x + lean * t + bend * t ** 2.5, y0 + top * (t - 0.18 * abs(bend) / max(top, 0.1) * t ** 3)], -1)

    def blade(self, spine, width, color, lift=0.3, tip=0.0):
        """Tapered ribbon, light on one side and dark on the other. width in card heights."""
        p = self.px(spine)
        d = np.gradient(p, axis=0)
        side = np.stack([-d[:, 1], d[:, 0]], -1) / np.maximum(np.linalg.norm(d, axis=1), 1e-3)[:, None]
        t = np.linspace(0, 1, len(p))[:, None]
        half = side * np.maximum(1 - t ** 2.2, tip) * width * self.h / 2
        color = np.array(color)
        self.poly(np.vstack([p - half, p[::-1]]), color * 1.12, lift)
        self.poly(np.vstack([p, (p + half)[::-1]]), color * 0.88, lift)

    def blob(self, at, rx, ry, angle, color, lift=0.0):
        """Ellipse; radii in card heights."""
        t = np.linspace(0, 2 * np.pi, 14)
        c, s = np.cos(angle), np.sin(angle)
        e = np.stack([np.cos(t) * rx, np.sin(t) * ry], -1) * self.h
        self.poly(self.px([at]) + e @ np.array([[c, -s], [s, c]]), color, lift)

    def head(self, at, petals, length, width, color, squash=0.6, centre=None, size=0.0):
        """A flower seen at a slant."""
        for k in range(petals):
            a = k * 2 * np.pi / petals + self.rng.normal(0, 0.08)
            way = np.array([np.cos(a), np.sin(a) * squash])
            base = self.px([at])[0]
            tip = base + way * np.array([1, -1]) * length * self.h
            across = np.array([way[1], way[0]]) * width * self.h / 2
            mid = base * 0.35 + tip * 0.65
            self.poly(np.array([base, mid + across, tip + across * 0.4, tip - across * 0.4, mid - across]),
                      np.array(color) * self.rng.uniform(0.82, 1.05))
        if centre is not None:
            self.blob(at, size, size * max(squash, 0.5), 0, centre)

    def done(self):
        size = (self.w // OVER, self.h // OVER)
        rgb = cv2.resize(self.rgb * self.a[..., None], size, interpolation=cv2.INTER_AREA)
        a = cv2.resize(self.a, size, interpolation=cv2.INTER_AREA)
        color, have = rgb.copy(), a[..., None].copy()
        for sigma in (1.5, 5, 20, 90):  # bleed outwards so mips stay clean
            w = cv2.GaussianBlur(a, (0, 0), sigma)[..., None]
            take = (1 - have) * np.clip(w * 30, 0, 1)
            color += take * cv2.GaussianBlur(rgb, (0, 0), sigma) / np.maximum(w, 1e-4)
            have += take
        a = a.copy()
        a[:2], a[:, :2], a[:, -2:] = 0, 0, 0
        return color / np.maximum(have, 1e-3), a


GREEN, YELLOW, STRAW, BROWN = (0.20, 0.30, 0.09), (0.34, 0.34, 0.10), (0.52, 0.42, 0.20), (0.36, 0.25, 0.13)


def grass(seed, count, low, high, width, mix, heads=0, head_color=STRAW):
    """Linear colours. `mix`: shares of green, yellowish and straw blades."""
    card = Card(seed, SIDE // 2, SIDE // 2)
    rng = card.rng
    palette = np.array([GREEN, YELLOW, STRAW])
    for k in range(count):
        depth = k / count
        x = 0.5 + (rng.random() - 0.5) * 0.6
        out = (x - 0.5) * 0.45
        top = rng.uniform(low, high) * (1 - 0.5 * abs(x - 0.5))
        spine = card.spine(x, top, out + rng.normal(0, 0.05), rng.normal(0, 0.12) + out * 0.3)
        spine[:, 0] = spine[:, 0].clip(0.02, 0.98)
        color = palette[rng.choice(3, p=mix)] * (0.55 + 0.45 * depth) * rng.uniform(0.8, 1.2)
        if k > count - heads * 1.5 and heads and rng.random() < 0.67:
            card.blade(spine, width * 0.45, np.array(head_color) * 0.8, 0.2, 0.6)
            for j in range(26):
                t = 0.68 + 0.32 * j / 26
                at = np.array([np.interp(t, np.linspace(0, 1, 14), spine[:, i]) for i in (0, 1)])
                spread = 0.02 * np.sin(np.pi * min((t - 0.64) / 0.4, 1)) + 0.003
                card.blob(at + [rng.normal(0, spread), 0], 0.0035, 0.010, rng.normal(0, 0.5), np.array(head_color) * rng.uniform(0.7, 1.15))
        else:
            card.blade(spine, width * rng.uniform(0.7, 1.3), color)
    color, a = card.done()
    mean = (color * a[..., None]).sum((0, 1)) / a.sum()
    return color * (0.25 / mean), a


def stems(card, tops, color, width=0.008, base=0.5):
    for x, y in tops:
        card.blade(np.stack([np.linspace(base + (x - base) * 0.25, x, 10), np.linspace(0, y, 10)], -1), width, color, 0.2, 0.8)


def rosette(card, count, reach, width, color):
    for k in range(count):
        side = card.rng.uniform(-1, 1)
        card.blade(card.spine(0.5, reach * card.rng.uniform(0.3, 1), side * 0.28, side * 0.14), width, np.array(color) * card.rng.uniform(0.7, 1.2))


def flowers():
    leaf = np.array((0.09, 0.15, 0.04))
    cards = []

    def new(seed):
        cards.append(Card(seed, SIDE // 4, SIDE // 2))
        return cards[-1], cards[-1].rng
    gold = (0.85, 0.52, 0.015)

    c, rng = new(1)  # dandelion
    tops = [(0.25, 0.62), (0.5, 0.86), (0.76, 0.72), (0.62, 0.48)]
    rosette(c, 15, 0.3, 0.05, leaf * 1.2)
    stems(c, tops, (0.17, 0.17, 0.07), 0.014)
    for at in tops:
        c.head(at, 22, 0.075, 0.022, gold, 0.6)
        c.head(at, 14, 0.045, 0.02, (0.95, 0.66, 0.04), 0.6)

    c, rng = new(2)  # dandelion clock
    tops = [(0.3, 0.72), (0.6, 0.9), (0.72, 0.58)]
    rosette(c, 15, 0.3, 0.05, leaf * 1.2)
    stems(c, tops, (0.17, 0.16, 0.08), 0.013)
    for x, y in tops:
        c.blob((x, y), 0.068, 0.068, 0, (0.42, 0.43, 0.40))
        for k in range(70):
            a, r = rng.uniform(0, 6.28), 0.068 * np.sqrt(rng.random())
            c.blob((x + np.cos(a) * r * 2, y + np.sin(a) * r), 0.007, 0.007, 0, np.array((0.72, 0.72, 0.68)) * rng.uniform(0.7, 1.1))
        c.blob((x, y), 0.015, 0.015, 0, (0.22, 0.16, 0.08))

    c, rng = new(3)  # oxeye daisy
    tops = [(0.2, 0.66), (0.42, 0.9), (0.66, 0.78), (0.84, 0.56), (0.55, 0.55)]
    rosette(c, 12, 0.25, 0.022, leaf)
    stems(c, tops, leaf * 1.2, 0.009)
    for at in tops:
        c.head(at, 18, 0.07, 0.022, (0.80, 0.80, 0.76), rng.uniform(0.45, 0.75), gold, 0.024)

    c, rng = new(4)  # creeping buttercup
    tops = [(0.15, 0.5), (0.34, 0.72), (0.52, 0.9), (0.72, 0.66), (0.88, 0.5), (0.45, 0.48)]
    rosette(c, 20, 0.42, 0.04, leaf * 1.1)
    stems(c, tops, leaf * 1.3, 0.008)
    for at in tops:
        c.head(at, 5, 0.045, 0.046, (0.90, 0.66, 0.02), 0.7, (0.6, 0.42, 0.02), 0.014)

    def spike(card, x, top, start, step, draw, taper=1.0):
        stems(card, [(x, top)], leaf * 1.2, 0.012)
        for y in np.arange(top, start, -step):
            t = (top - y) / (top - start)
            for side in (-1, 1):
                draw((x + side * (0.03 + 0.07 * min(t * 2.2, 1) * taper) * card.rng.uniform(0.6, 1.1), y + card.rng.normal(0, step * 0.3)), side, 0.35 + 0.65 * min(t * 2, 1))

    def leaves(card, x, top, width, color, reach=0.28):
        for y in np.arange(0.04, top, 0.035):
            side = card.rng.choice([-1, 1])
            card.blade(card.spine(x, 0.10, side * reach * (1 - 0.5 * y), side * 0.05, y0=y), width, np.array(color) * card.rng.uniform(0.7, 1.2))

    c, rng = new(5)  # foxglove: bells hanging on one tall spike
    rosette(c, 12, 0.24, 0.07, leaf * 1.2)
    leaves(c, 0.5, 0.36, 0.04, leaf * 1.2)
    spike(c, 0.5, 0.97, 0.38, 0.032, lambda at, side, s: (
        c.blob(at, 0.020 * s, 0.034 * s, side * 0.55, np.array((0.50, 0.10, 0.34)) * rng.uniform(0.8, 1.2)),
        c.blob((at[0] + side * 0.028 * s, at[1] - 0.02 * s), 0.013 * s, 0.009 * s, side * 0.5, (0.72, 0.36, 0.56))))

    c, rng = new(6)  # fireweed
    for x, top in ((0.3, 0.8), (0.68, 0.72), (0.5, 0.97)):
        leaves(c, x, top * 0.55, 0.02, leaf * 1.1, 0.2)
        spike(c, x, top, top * 0.58, 0.022, lambda at, side, s: c.head(at, 4, 0.032 * s, 0.03 * s, np.array((0.62, 0.10, 0.36)) * rng.uniform(0.8, 1.2), 0.8), 0.8)

    c, rng = new(7)  # pearly everlasting
    for x, top in ((0.2, 0.7), (0.42, 0.88), (0.64, 0.95), (0.82, 0.74)):
        stems(c, [(x, top)], (0.20, 0.23, 0.15), 0.01)
        leaves(c, x, top * 0.85, 0.014, (0.15, 0.19, 0.11), 0.15)
        for k in range(26):
            a, r = rng.uniform(0, 6.28), np.sqrt(rng.random())
            at = (x + np.cos(a) * r * 0.14, top + np.sin(a) * r * 0.03)
            c.blob(at, 0.013, 0.012, 0, np.array((0.78, 0.77, 0.70)) * rng.uniform(0.75, 1.05))
            c.blob(at, 0.004, 0.004, 0, (0.55, 0.40, 0.10))

    c, rng = new(8)  # seashore lupine
    for k in range(16):
        at = np.array([rng.uniform(0.15, 0.85), rng.uniform(0.08, 0.5)])
        c.head(at, 8, 0.065, 0.02, leaf * np.array((1.2, 1.2, 1.5)) * rng.uniform(0.7, 1.2), 0.6)
    for x, top in ((0.28, 0.76), (0.72, 0.7), (0.5, 0.94)):
        spike(c, x, top, top * 0.6, 0.026, lambda at, side, s: c.blob(at, 0.019 * s, 0.015 * s, side * 0.4, np.array((0.20, 0.16, 0.55)) * rng.uniform(0.75, 1.3)), 0.7)
    return [card.done() for card in cards]


def sheet(cards, columns):
    out = np.zeros((SIDE, SIDE, 4), np.float32)
    w, h = SIDE // columns, SIDE // 2
    for i, (rgb, a) in enumerate(cards):
        out[i // columns * h:(i // columns + 1) * h, i % columns * w:(i % columns + 1) * w] = np.dstack([mips.to_srgb(rgb), a])
    return out


if __name__ == "__main__":
    turf = [grass(1, 170, 0.45, 0.95, 0.018, (0.72, 0.22, 0.06)), grass(2, 130, 0.5, 0.98, 0.015, (0.6, 0.28, 0.12), 12, (0.42, 0.33, 0.20)),
            grass(3, 110, 0.5, 0.99, 0.013, (0.42, 0.36, 0.22), 34, (0.46, 0.34, 0.20)), grass(4, 120, 0.5, 0.97, 0.013, (0.06, 0.24, 0.70), 24, BROWN)]
    layers = [(sheet(turf, 2), (2, 2)), (sheet(flowers(), 4), (4, 2))]
    os.makedirs(sys.argv[1], exist_ok=True)
    mips.write(f"{sys.argv[1]}/meadow_albedo.raw", SIDE, SIDE, [mips.chain(image, True, tiles) for image, tiles in layers])
    view = np.hstack([image[..., [2, 1, 0]] * image[..., 3:] + 0.25 * (1 - image[..., 3:]) for image, _ in layers])
    cv2.imwrite(f"{sys.argv[1]}/meadow.png", cv2.resize(view, (1000, 500), interpolation=cv2.INTER_AREA).clip(0, 1) * 255)

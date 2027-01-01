"""Planning sheets for the default map: draw on a copy, read the marks back.

  python tools/plan_sheet.py render                      # start-area and overview sheets
  python tools/plan_sheet.py render --center X Z --size M --name NAME
  python tools/plan_sheet.py read docs/planning/start_marked.png [--sheet start]

Coordinates are game metres: +x east, +z south. Dev aid only.
"""
import argparse
import json
import sys
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw, ImageFont

REPO = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPO / "tools" / "mapbake"))
import csmap  # noqa: E402

OUT = REPO / "docs" / "planning"
PX, PAD = 2800, 90  # map pixels, margin for labels
FONT = cv2.FONT_HERSHEY_SIMPLEX
# BGR. Nothing here is near pure red or yellow, which are reserved for marks.
WATER, RIVER, INK = (215, 175, 140), (190, 130, 70), (40, 40, 40)
ROAD = {0: (60, 60, 60), 1: (60, 60, 60), 2: (70, 70, 70), 3: (80, 80, 80),
        4: (80, 80, 80), 5: (110, 110, 110), 6: (130, 130, 130), 7: (120, 60, 120)}


def text(img, s, x, y, scale=0.5, colour=INK, centre=False):
    (w, h), _ = cv2.getTextSize(s, FONT, scale, 1)
    if centre:
        x, y = x - w / 2, y + h / 2
    p = (int(x), int(y))
    cv2.putText(img, s, p, FONT, scale, (255, 255, 255), 4, cv2.LINE_AA)
    cv2.putText(img, s, p, FONT, scale, colour, 1, cv2.LINE_AA)


def render(m, name, cx, cz, size):
    x0, z0, mpp = cx - size / 2, cz - size / 2, size / PX
    px = lambda a: np.round((np.asarray(a, float) - [x0, z0]) / mpp).astype(np.int32)
    h = m["HGT0"] if size <= 12000 else m["HGT1"]
    c = x0 + (np.arange(PX) + 0.5) * mpp
    r = z0 + (np.arange(PX) + 0.5) * mpp
    mx = np.tile((c - h["ox"]) / h["spacing"], (PX, 1)).astype(np.float32)
    mz = np.tile(((r - h["oz"]) / h["spacing"])[:, None], (1, PX)).astype(np.float32)
    height = (h["off"] + h["raw"].astype(np.float32) * h["scale"]).astype(np.float32)
    y = cv2.remap(height, mx, mz, cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE) - m["sea"]

    gz, gx = np.gradient(cv2.GaussianBlur(y, (0, 0), 1.0), mpp)
    n = np.dstack([-gx * 1.6, -gz * 1.6, np.ones_like(y)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    shade = n @ (np.array([-1.0, -1.0, 1.4]) / np.linalg.norm([-1.0, -1.0, 1.4]))
    tint = [np.interp(y, [0, 60, 200, 450], v) for v in
            ([176, 150, 140, 190], [208, 205, 190, 198], [184, 205, 190, 198])]
    img = np.clip(np.dstack(tint) * (0.45 + 0.75 * shade[..., None]), 0, 255).astype(np.uint8)

    minor, major = (10, 50) if size <= 12000 else (50, 250)
    smooth = cv2.GaussianBlur(y, (0, 0), 1.5)
    for step, colour in ((minor, (110, 140, 160)), (major, (45, 75, 110))):
        band = np.floor(smooth / step)
        edge = np.zeros(band.shape, bool)
        edge[:-1] |= band[:-1] != band[1:]
        edge[:, :-1] |= band[:, :-1] != band[:, 1:]
        edge &= smooth > 1
        if step == major:
            edge = cv2.dilate(edge.astype(np.uint8), np.ones((2, 2), np.uint8)) > 0
        img[edge] = colour
    img[y <= 0] = WATER

    for lake in m["LAKE"]:
        rings = [px(ring) for ring in lake["rings"]]
        cv2.fillPoly(img, rings, WATER)
        cv2.polylines(img, rings, True, RIVER, 1, cv2.LINE_AA)
    for river in m["RIVR"]:
        w = float(np.median(river["pts"][:, 3]))
        cv2.polylines(img, [px(river["pts"][:, :2])], False, RIVER, max(1, int(w / mpp)), cv2.LINE_AA)
    wide = size <= 12000
    for road in sorted(m["ROAD"], key=lambda r: -r["cls"]):
        p = px(road["pts"][:, [0, 2]])
        cls = road["cls"]
        t = (5 if cls <= 1 else 3 if cls <= 4 else 1) if wide else (3 if cls <= 1 else 1)
        cv2.polylines(img, [p], False, ROAD[cls], t, cv2.LINE_AA)
        if cls <= 1 and t > 2:
            cv2.polylines(img, [p], False, (245, 245, 245), 1, cv2.LINE_AA)

    # One label per road or water name, where it does not collide.
    taken = []
    named = {}
    for item in sorted(m["ROAD"], key=lambda r: (r["cls"], -len(r["pts"]))):
        if item["name"] and (wide or item["cls"] <= 2):
            named.setdefault(item["name"], (px(item["pts"][:, [0, 2]]), INK))
    for item in m["RIVR"]:
        if item["name"]:
            named.setdefault(item["name"], (px(item["pts"][:, :2]), (130, 70, 20)))
    for item in m["LAKE"]:
        if item["name"]:
            ring = px(item["rings"][0])
            named.setdefault(item["name"], (ring.mean(0)[None].astype(int), (130, 70, 20)))
    for label, (p, colour) in named.items():
        p = p[((p > 40) & (p < PX - 40)).all(1)]
        if not len(p):
            continue
        w = len(label) * 10 + 8
        for x, z in p[[len(p) // 2, len(p) // 4, 3 * len(p) // 4]]:
            if all(abs(x - a) > (w + b) / 2 or abs(z - d) > 18 for a, d, b in taken):
                taken.append((x, z, w))
                text(img, label, x, z - 5, 0.5, colour, True)
                break

    start = json.loads((OUT / "start_area.json").read_text())
    at = px([start["x"], start["z"]])
    cv2.line(img, tuple(map(int, px(start["from"]))), tuple(map(int, at)), (180, 0, 180), 3, cv2.LINE_AA)
    cv2.circle(img, tuple(map(int, at)), max(8, int(start["radius"] / mpp)), (180, 0, 180), 3, cv2.LINE_AA)
    text(img, "START", at[0], at[1] - max(8, start["radius"] / mpp) - 12, 0.7, (150, 0, 150), True)

    grid = 500 if size <= 12000 else 2000
    sheet = np.full((PX + 2 * PAD, PX + 2 * PAD, 3), 255, np.uint8)
    for axis, lo in ((0, x0), (1, z0)):
        for v in range(int(np.ceil(lo / grid)) * grid, int(lo + size) + 1, grid):
            i = min(PX - 1, int(round((v - lo) / mpp)))
            if axis == 0:
                img[:, i] = (img[:, i] * 0.5).astype(np.uint8)
                for yy in (PAD - 18, PAD + PX + 30):
                    text(sheet, str(v), PAD + i, yy, 0.5, centre=True)
            else:
                img[i] = (img[i] * 0.5).astype(np.uint8)
                for xx in (PAD / 2, PAD + PX + PAD / 2):
                    text(sheet, str(v), xx, PAD + i, 0.5, centre=True)
    sheet[PAD:PAD + PX, PAD:PAD + PX] = img
    text(sheet, f"{name}: game metres, x east across, z south down. Grid {grid} m, contours {minor}/{major} m above sea. "
         "Red = new road, yellow circle = start area.", PAD, 35, 0.8)
    cv2.imwrite(str(OUT / f"{name}.png"), sheet)
    (OUT / f"{name}.json").write_text(json.dumps(dict(x0=x0, z0=z0, mpp=mpp, pad=PAD, px=PX)))
    print(OUT / f"{name}.png", f"{mpp:.2f} m/px")


def thin(mask):
    """Zhang-Suen skeleton of a boolean image."""
    a = np.pad(mask, 1).astype(np.uint8)
    while True:
        changed = False
        for first in (True, False):
            p = [np.roll(a, s, (0, 1)) for s in
                 ((1, 0), (1, -1), (0, -1), (-1, -1), (-1, 0), (-1, 1), (0, 1), (1, 1))]
            n = sum(p)
            turns = sum((p[i] == 0) & (p[(i + 1) % 8] == 1) for i in range(8))
            N, E, S, W = p[0], p[2], p[4], p[6]
            side = (N * E * S == 0) & (E * S * W == 0) if first else (N * E * W == 0) & (N * S * W == 0)
            drop = (a == 1) & (n >= 2) & (n <= 6) & (turns == 1) & side
            if drop.any():
                a[drop] = 0
                changed = True
        if not changed:
            return a[1:-1, 1:-1] > 0


def longest_paths(points):
    """Splits skeleton pixels into polylines, longest first."""
    left = set(points)

    def far(start):
        back, queue = {start: None}, [start]
        for x, y in queue:
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    q = (x + dx, y + dy)
                    if q in left and q not in back:
                        back[q] = (x, y)
                        queue.append(q)
        return queue[-1], back

    while left:
        a, _ = far(next(iter(left)))
        b, back = far(a)
        path = [b]
        while back[path[-1]] is not None:
            path.append(back[path[-1]])
        left.difference_update(path)
        if len(path) >= 12:
            yield path


def read_marks(marked, name):
    t = json.loads((OUT / f"{name}.json").read_text())
    a, b = cv2.imread(str(OUT / f"{name}.png")), cv2.imread(str(marked))
    if b is None or a.shape != b.shape:
        sys.exit(f"{marked}: must be a copy of {name}.png at its original size")
    changed = np.abs(a.astype(int) - b).max(2) > 60
    hsv = cv2.cvtColor(b, cv2.COLOR_BGR2HSV)
    hue, strong = hsv[..., 0].astype(int), (hsv[..., 1] > 150) & (hsv[..., 2] > 150) & changed
    red = strong & ((hue <= 8) | (hue >= 172))
    yellow = strong & (hue >= 22) & (hue <= 36)
    world = lambda x, y: [round(t["x0"] + (x - t["pad"]) * t["mpp"], 1), round(t["z0"] + (y - t["pad"]) * t["mpp"], 1)]
    roads, areas = [], []
    close = np.ones((5, 5), np.uint8)
    n, labels, stats, _ = cv2.connectedComponentsWithStats(cv2.morphologyEx(red.astype(np.uint8), cv2.MORPH_CLOSE, close))
    for i in range(1, n):
        x, y, w, h, _ = stats[i]
        ys, xs = np.nonzero(thin(labels[y:y + h, x:x + w] == i))
        for path in longest_paths(zip(xs.tolist(), ys.tolist())):
            line = cv2.approxPolyDP((np.array(path) + [x, y]).astype(np.int32), 3.0, False)[:, 0]
            roads.append([world(*p) for p in line.tolist()])
    found = cv2.morphologyEx(yellow.astype(np.uint8), cv2.MORPH_CLOSE, close)
    for c in cv2.findContours(found, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_SIMPLE)[0]:
        (x, y), r = cv2.minEnclosingCircle(c)
        if r >= 6:
            cx, cz = world(x, y)
            areas.append(dict(x=cx, z=cz, radius=round(r * t["mpp"], 1)))
    return dict(sheet=name, new_roads=roads, start_areas=areas)


TITLE = REPO / "godot" / "ui" / "images" / "cape_flattery_map.webp"


# Title map labels, in game metres (x east, z south).
TITLE_SEAS = [("PACIFIC  OCEAN", -17500, 4000, 40, 0.25, 90),
              ("STRAIT  OF  JUAN  DE  FUCA", 5500, -13800, 32, 0.18, -22)]
TITLE_CAPE = (-6000, -15800)
TITLE_WATERS = [("Ozette Lake", -300, 13200), ("Dickey Lake", 9200, 16000),
                ("Hoko River", 12600, 4600), ("Tsoo-Yess River", 3400, 900)]


def title_map(m, out=TITLE, cx=-8000.0, cz=0.0, tall=36000.0, width=2560, height=1440):
    """The player-facing topographic map on the title screen: no grid, marks or dev labels."""
    bw, bh = width * 2, height * 2  # drawn at twice the size and averaged down
    mpp = tall / bh
    x0, z0 = cx - mpp * bw / 2, cz - tall / 2
    px = lambda a: np.round((np.asarray(a, float) - [x0, z0]) / mpp).astype(np.int32)

    def sample(layer, data):
        c = x0 + (np.arange(bw) + 0.5) * mpp
        r = z0 + (np.arange(bh) + 0.5) * mpp
        mx = np.tile((c - layer["ox"]) / layer["spacing"], (bh, 1)).astype(np.float32)
        mz = np.tile(((r - layer["oz"]) / layer["spacing"])[:, None], (1, bw)).astype(np.float32)
        return cv2.remap(data, mx, mz, cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE)

    def blend(img, colour, alpha):
        a = alpha.astype(np.float32)[..., None]
        img += (np.float32(colour) - img) * a

    metres = lambda h: sample(h, (h["off"] + h["raw"].astype(np.float32) * h["scale"]).astype(np.float32)) - m["sea"]
    y = metres(m["HGT1"])
    fine = metres(m["HGT0"])  # the 8 m grid covers only the middle; fade it in
    reach = -m["HGT0"]["ox"] - 500
    xs = np.abs(x0 + (np.arange(bw) + 0.5) * mpp)
    zs = np.abs(z0 + (np.arange(bh) + 0.5) * mpp)
    weight = np.clip((reach - np.maximum(xs[None, :], zs[:, None])) / 1500, 0, 1).astype(np.float32)
    y += (fine - y) * weight
    del fine, weight
    cover = sample(m["MASK"], m["MASK"]["data"]).astype(np.float32) / 255

    # Colours are BGR. Land: tint by height, then woods, rock and sand from the cover mask.
    stops = [0, 40, 150, 350, 700]
    img = np.dstack([np.interp(y, stops, v) for v in
                     ([164, 150, 140, 150, 196], [208, 201, 189, 184, 205],
                      [202, 196, 188, 197, 214])]).astype(np.float32)
    blend(img, (118, 152, 120), cv2.GaussianBlur(cover[..., 0], (0, 0), 3) * 0.75)
    blend(img, (160, 166, 170), cover[..., 2] * 0.6)
    blend(img, (170, 214, 232), cover[..., 3] * 0.9)

    gz, gx = np.gradient(cv2.GaussianBlur(y, (0, 0), 2.5), mpp)
    n = np.dstack([-gx * 2.2, -gz * 2.2, np.ones_like(y)])
    n /= np.linalg.norm(n, axis=2, keepdims=True)
    sun = np.array([-1.0, -1.0, 1.3], np.float32)
    shade = n @ (sun / np.linalg.norm(sun))
    img *= (1.0 + 0.62 * (shade - sun[2] / np.linalg.norm(sun)))[..., None]
    del n, gx, gz, cover

    smooth = cv2.GaussianBlur(y, (0, 0), 5)
    for step, thick, alpha in ((50, 2, 0.16), (250, 3, 0.32)):
        band = np.floor(smooth / step)
        edge = np.zeros(band.shape, np.uint8)
        edge[:-1] |= band[:-1] != band[1:]
        edge[:, :-1] |= band[:, :-1] != band[:, 1:]
        edge &= (smooth > 5).astype(np.uint8)
        blend(img, (70, 98, 120), cv2.dilate(edge, np.ones((thick, thick), np.uint8)) * alpha)

    # Sea, deeper blue offshore, then lakes in the shallow colour.
    sea = y <= 0
    offshore = cv2.distanceTransform(sea.astype(np.uint8), cv2.DIST_L2, 5) * mpp
    water = np.dstack([np.interp(offshore, [0, 500, 3000, 12000], v) for v in
                       ([204, 190, 168, 146], [196, 172, 143, 116], [164, 134, 103, 80])])
    img[sea] = water[sea]
    img = np.clip(img, 0, 255).astype(np.uint8)
    del water, offshore
    shore, lake_fill, stream = (128, 106, 82), (202, 186, 156), (188, 156, 112)
    coast, _ = cv2.findContours(sea.astype(np.uint8), cv2.RETR_LIST, cv2.CHAIN_APPROX_TC89_L1)
    inner = [c for c in coast if len(c) > 12]
    cv2.polylines(img, inner, True, shore, 3, cv2.LINE_AA)
    for river in m["RIVR"]:
        w = float(np.median(river["pts"][:, 3]))
        if river["name"] or w > 8:
            cv2.polylines(img, [px(river["pts"][:, :2])], False, stream,
                          max(2, int(round(w / mpp))), cv2.LINE_AA)
    for lake in m["LAKE"]:
        rings = [px(ring) for ring in lake["rings"]]
        cv2.fillPoly(img, rings, lake_fill, cv2.LINE_AA)
        cv2.polylines(img, rings, True, shore, 2, cv2.LINE_AA)

    # Main roads cased, local streets thin; logging tracks are left off.
    roads = sorted((r for r in m["ROAD"] if r["cls"] <= 5), key=lambda r: -r["cls"])
    for r in roads:
        if r["cls"] > 2:
            cv2.polylines(img, [px(r["pts"][:, [0, 2]])], False, (112, 132, 146), 2, cv2.LINE_AA)
    main_roads = [px(r["pts"][:, [0, 2]]) for r in roads if r["cls"] <= 2]
    cv2.polylines(img, main_roads, False, (74, 100, 128), 9, cv2.LINE_AA)
    cv2.polylines(img, main_roads, False, (214, 240, 250), 5, cv2.LINE_AA)
    img = cv2.resize(img, (width, height), interpolation=cv2.INTER_AREA)

    page = Image.fromarray(img[..., ::-1])
    draw = ImageDraw.Draw(page)

    def label(s, x, z, points, colour, halo, font="georgiai.ttf", spacing=0.0, angle=0):
        f = ImageFont.truetype(font, points)
        gap = points * spacing
        width = sum(draw.textlength(ch, font=f) + gap for ch in s) - gap
        tile = Image.new("RGBA", (int(width) + 20, int(points * 1.5) + 20))
        d, at = ImageDraw.Draw(tile), 10.0
        for ch in s:
            d.text((at, 10), ch, font=f, fill=colour, stroke_width=2 if halo else 0, stroke_fill=halo)
            at += d.textlength(ch, font=f) + gap
        tile = tile.rotate(angle, expand=True, resample=Image.BICUBIC)
        u, v = (np.array([x, z]) - [x0, z0]) / (mpp * 2)
        page.paste(tile, (int(u - tile.width / 2), int(v - tile.height / 2)), tile)

    pale, deep, halo = (222, 234, 242), (38, 74, 104), (232, 236, 220)
    for s, x, z, points, spacing, angle in TITLE_SEAS:
        label(s, x, z, points, pale, None, spacing=spacing, angle=angle)
    label("Cape Flattery", *TITLE_CAPE, 32, (40, 48, 40), halo, "georgiab.ttf")
    for s, x, z in TITLE_WATERS:
        label(s, x, z, 23, deep, halo)
    page.save(out, "WEBP", quality=92, method=6)
    print(out, f"{mpp * 2:.2f} m/px")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    sub = ap.add_subparsers(dest="cmd", required=True)
    r = sub.add_parser("render")
    r.add_argument("--center", nargs=2, type=float)
    r.add_argument("--size", type=float, default=7000.0)
    r.add_argument("--name", default="custom")
    d = sub.add_parser("read")
    d.add_argument("marked", type=Path)
    d.add_argument("--sheet", default="start")
    sub.add_parser("title")
    args = ap.parse_args()
    if args.cmd == "read":
        print(json.dumps(read_marks(args.marked, args.sheet)))
        return
    m = csmap.read(REPO / "mapssources" / "presets" / "cape_flattery.csmap")
    if args.cmd == "title":
        title_map(m)
    elif args.center:
        render(m, args.name, *args.center, args.size)
    else:
        start = json.loads((OUT / "start_area.json").read_text())
        render(m, "start", round(start["x"] / 500) * 500, round(start["z"] / 500) * 500, 7000.0)
        render(m, "overview", 0.0, 0.0, 40000.0)


if __name__ == "__main__":
    main()

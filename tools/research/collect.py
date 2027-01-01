"""Save reference pictures with their source, licence and purpose.

  python -I tools/research/collect.py add <area> --group forest_aerial --name hoh_valley_from_above \\
      --url <image file> --page <web page> --title "..." --author "..." --licence "CC BY 2.0" \\
      --shows "what is visible" --use "what the game should take from it"
  python -I tools/research/collect.py sheets <area>    contact sheets, one per group
  python -I tools/research/collect.py check <area>     files and catalogue agree, no duplicates

<area> is a folder under research/. Pictures go to <area>/images/<group>/<name>.jpg and the
catalogue to <area>/catalogue.csv. Groups and areas have a size limit. Pictures are for private reference only, never game assets.
"""
import argparse
import csv
import io
import re
import site
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

# Isolated mode (-I) hides per-user packages, which is where Pillow is installed.
sys.path.append(site.getusersitepackages())
from PIL import Image, ImageDraw  # noqa: E402

ROOT = Path(__file__).resolve().parents[2] / "research"
FIELDS = ["group", "name", "shows", "use", "title", "author", "licence", "page", "url", "width", "height"]
MAX_BYTES = 30_000_000
MAX_SIDE = 2000
# Enough to learn from without spending effort on near-repeats.
GROUP_LIMIT = {"plants": 25}
DEFAULT_GROUP_LIMIT = 5
AREA_LIMIT = 70
Image.MAX_IMAGE_PIXELS = 120_000_000


def rows(area):
    path = area / "catalogue.csv"
    if not path.exists():
        return []
    with path.open(encoding="utf-8", newline="") as f:
        return list(csv.DictReader(f))


def download(url):
    if not url.startswith("https://"):
        raise SystemExit("only https image links")
    request = urllib.request.Request(url, headers={"User-Agent": "reference-image-fetch/1.0"})
    for attempt in range(3):
        try:
            with urllib.request.urlopen(request, timeout=40) as reply:
                data = reply.read(MAX_BYTES + 1)
            if len(data) > MAX_BYTES:
                raise SystemExit("file too large")
            return data
        except urllib.error.HTTPError as error:
            if error.code != 429 or attempt == 2:
                raise SystemExit(f"{error.code} for {url}")
            wait = error.headers.get("Retry-After", "")
            time.sleep(min(int(wait) if wait.isdigit() else 15, 60))


def similar(picture):
    """64-bit difference hash."""
    grey = picture.convert("L").resize((9, 8), Image.LANCZOS)
    p = list(grey.getdata())
    return sum((p[y * 9 + x] > p[y * 9 + x + 1]) << (y * 8 + x) for y in range(8) for x in range(8))


def add(area, a):
    for value in (a.group, a.name):
        if not re.fullmatch(r"[a-z0-9_]{3,60}", value):
            raise SystemExit(f"use lower_case_names: {value}")
    known = rows(area)
    if any(r["url"] == a.url or (r["group"], r["name"]) == (a.group, a.name) for r in known):
        raise SystemExit("already in the catalogue")
    if len(known) >= AREA_LIMIT:
        raise SystemExit(f"{area.name} has its {AREA_LIMIT} pictures, which is enough. Collect no more: finish the written lists and README.md")
    if sum(r["group"] == a.group for r in known) >= GROUP_LIMIT.get(a.group, DEFAULT_GROUP_LIMIT):
        raise SystemExit(f"group {a.group} is full, which is enough. Go on to the next group")
    picture = Image.open(io.BytesIO(download(a.url))).convert("RGB")
    if min(picture.size) < 360:
        raise SystemExit(f"too small: {picture.size}")
    picture.thumbnail((MAX_SIDE, MAX_SIDE), Image.LANCZOS)
    target = area / "images" / a.group / f"{a.name}.jpg"
    target.parent.mkdir(parents=True, exist_ok=True)
    # Re-encoding drops everything in the download that is not pixels.
    picture.save(target, quality=88)
    row = {k: getattr(a, k, "") for k in FIELDS} | {"width": picture.width, "height": picture.height}
    path = area / "catalogue.csv"
    fresh = not path.exists()
    with path.open("a", encoding="utf-8", newline="") as f:
        writer = csv.DictWriter(f, FIELDS)
        if fresh:
            writer.writeheader()
        writer.writerow(row)
    print(f"saved {target.relative_to(ROOT.parent).as_posix()} {picture.size}")


def sheets(area):
    groups = {}
    for r in rows(area):
        groups.setdefault(r["group"], []).append(r)
    out = area / "sheets"
    out.mkdir(exist_ok=True)
    for group, items in groups.items():
        wide = 3
        sheet = Image.new("RGB", (wide * 480, ((len(items) + wide - 1) // wide) * 350), "white")
        draw = ImageDraw.Draw(sheet)
        for i, r in enumerate(items):
            picture = Image.open(area / "images" / group / f"{r['name']}.jpg")
            picture.thumbnail((470, 320))
            x, y = (i % wide) * 480 + 5, (i // wide) * 350 + 5
            sheet.paste(picture, (x, y))
            draw.text((x, y + 324), r["name"], fill="black")
        sheet.save(out / f"{group}.jpg", quality=85)
        print(f"{group}: {len(items)}")


def check(area):
    problems, seen, listed = [], {}, set()
    for r in rows(area):
        path = area / "images" / r["group"] / f"{r['name']}.jpg"
        listed.add(path)
        if not path.exists():
            problems.append(f"missing file {path.name}")
            continue
        for key in ("page", "licence", "shows", "use"):
            if not r[key].strip():
                problems.append(f"{r['name']}: no {key}")
        value = similar(Image.open(path))
        for other, name in seen.items():
            if bin(value ^ other).count("1") <= 4:
                problems.append(f"{r['name']} looks like {name}")
        seen[value] = r["name"]
    problems += [f"not catalogued: {p.name}" for p in (area / "images").rglob("*.jpg") if p not in listed]
    print("\n".join(problems) or f"ok, {len(listed)} pictures")
    return 1 if problems else 0


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("command", choices=["add", "sheets", "check"])
    parser.add_argument("area")
    for field in FIELDS[:-2]:
        parser.add_argument(f"--{field}", default="")
    args = parser.parse_args()
    if not re.fullmatch(r"[a-z0-9_]+", args.area):
        raise SystemExit("area is a folder name")
    folder = ROOT / args.area
    folder.mkdir(parents=True, exist_ok=True)
    sys.exit({"add": lambda: add(folder, args), "sheets": lambda: sheets(folder), "check": lambda: check(folder)}[args.command]())

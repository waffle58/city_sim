"""Downloads every external source into cache/. Safe to rerun: existing files are kept."""
import io
import json
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
import zlib
from concurrent.futures import ThreadPoolExecutor

import numpy as np
import tifffile

import frame as f

AGENT = {"User-Agent": "Mozilla/5.0"}
LIDAR = "https://elevation.nationalmap.gov/arcgis/rest/services/3DEPElevation/ImageServer/exportImage"
SEABED = "https://gis.ngdc.noaa.gov/arcgis/rest/services/DEM_mosaics/DEM_all/ImageServer/exportImage"
NAIP = "https://basemap.nationalmap.gov/arcgis/rest/services/USGSImageryOnly/MapServer/tile/{z}/{y}/{x}"
SAT = "https://tiles.maps.eox.at/wmts/1.0.0/s2cloudless_3857/default/g/{z}/{y}/{x}.jpg"
COVER = "https://esa-worldcover.s3.eu-central-1.amazonaws.com/v200/2021/map/ESA_WorldCover_10m_2021_v200_{t}_Map.tif"
CANOPY = "https://dataforgood-fb-data.s3.amazonaws.com/forests/v1/alsgedi_global_v6_float/chm/{q}.tif"
NHD = "https://hydro.nationalmap.gov/arcgis/rest/services/nhd/MapServer/{layer}/query"


def get(url, headers=None, tries=4):
    """Body of a URL; empty when the server has no such tile."""
    for attempt in range(tries):
        try:
            req = urllib.request.Request(url, headers={**AGENT, **(headers or {})})
            with urllib.request.urlopen(req, timeout=60) as r:
                return r.read()
        except urllib.error.HTTPError as e:
            if e.code == 404:
                return b""
            if attempt == tries - 1:
                raise
            time.sleep(1.5 * (attempt + 1))
        except Exception:
            if attempt == tries - 1:
                raise
            time.sleep(1.5 * (attempt + 1))


def save(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_suffix(path.suffix + ".part")
    tmp.write_bytes(data)
    tmp.replace(path)


def tiles(kind, url, zoom, extent_m, ext):
    x0, y0 = f.world_to_global_px(-extent_m / 2, -extent_m / 2, zoom)
    x1, y1 = f.world_to_global_px(extent_m / 2, extent_m / 2, zoom)
    jobs = []
    for ty in range(int(y0 // 256), int(y1 // 256) + 1):
        for tx in range(int(x0 // 256), int(x1 // 256) + 1):
            p = f.CACHE / kind / str(zoom) / f"{tx}_{ty}.{ext}"
            if not p.exists():
                jobs.append((url.format(z=zoom, x=tx, y=ty), p))
    print(f"{kind} z{zoom}: {len(jobs)} tiles to fetch", flush=True)
    with ThreadPoolExecutor(16) as pool:
        list(pool.map(lambda j: save(j[1], get(j[0])), jobs))


def raster(name, url, half_m, spacing, workers):
    """Float elevation posts on the world grid, rows north to south: post i at -half + i * spacing."""
    out = f.CACHE / f"{name}.npy"
    if out.exists():
        return
    n = int(round(2 * half_m / spacing)) + 1
    step = 1000

    def part(rc):
        r, c = rc
        p = f.CACHE / name / f"{r}_{c}.tif"
        h, w = min(step, n - r), min(step, n - c)
        if not p.exists():
            edge = spacing / 2
            x0, y1 = f.world_to_mercator(-half_m + c * spacing - edge, -half_m + r * spacing - edge)
            x1, y0 = f.world_to_mercator(-half_m + (c + w) * spacing - edge, -half_m + (r + h) * spacing - edge)
            q = urllib.parse.urlencode(dict(
                bbox=f"{x0},{y0},{x1},{y1}", bboxSR=3857, imageSR=3857, size=f"{w},{h}", format="tiff",
                pixelType="F32", interpolation="RSP_BilinearInterpolation", f="image"))
            data = get(url + "?" + q, tries=8)
            tifffile.imread(io.BytesIO(data))
            save(p, data)
        return r, c, tifffile.imread(p).astype(np.float32)

    a = np.zeros((n, n), np.float32)
    with ThreadPoolExecutor(workers) as pool:
        for r, c, t in pool.map(part, [(r, c) for r in range(0, n, step) for c in range(0, n, step)]):
            a[r : r + t.shape[0], c : c + t.shape[1]] = t
    np.save(out, a)
    print(name, a.shape, float(a.min()), float(a.max()), flush=True)


class RangeFile(io.RawIOBase):
    """Seekable HTTP file so only the overview we need is transferred."""

    BLOCK = 1 << 20

    def __init__(self, url):
        self.url, self.pos, self.blocks = url, 0, {}
        req = urllib.request.Request(url, headers=AGENT, method="HEAD")
        with urllib.request.urlopen(req, timeout=60) as r:
            self.size = int(r.headers["Content-Length"])

    def seekable(self):
        return True

    def readable(self):
        return True

    def tell(self):
        return self.pos

    def seek(self, off, whence=0):
        self.pos = (0, self.pos, self.size)[whence] + off
        return self.pos

    def read(self, n=-1):
        end = self.size if n < 0 else min(self.size, self.pos + n)
        first, last = self.pos // self.BLOCK, max(end - 1, self.pos) // self.BLOCK
        missing = [b for b in range(first, last + 1) if b not in self.blocks]

        def load(b):
            a = b * self.BLOCK
            z = min(self.size, a + self.BLOCK) - 1
            self.blocks[b] = get(self.url, {"Range": f"bytes={a}-{z}"})

        with ThreadPoolExecutor(8) as pool:
            list(pool.map(load, missing))
        raw = b"".join(self.blocks[b] for b in range(first, last + 1))
        a = self.pos - first * self.BLOCK
        out = raw[a : a + end - self.pos]
        self.pos = end
        return out


def canopy():
    """Meta/WRI 1.19 m canopy height, reduced 8x8 to cover fraction and dominant height."""
    half = 20037508.342789244
    res = 2 * half / (256 * 2**17)
    for q in ("021221101", "021221110", "021221111", "021221112", "021221113", "021221130", "021221131"):
        out = f.CACHE / "canopy" / f"{q}.npz"
        if out.exists():
            continue
        src = RangeFile(CANOPY.format(q=q))
        with tifffile.TiffFile(src) as t:
            page = t.pages[0]
            tie = page.tags["ModelTiepointTag"].value
            offsets, counts = np.array(page.dataoffsets), np.array(page.databytecounts)
        # 1.19 m pixels are zoom 17; keep everything in zoom-14 pixels (8x8 blocks).
        gx = round((tie[3] + half) / res)
        gy = round((half - tie[4]) / res)
        y0, y1 = (f.world_to_global_px(0, s * f.WORLD_M / 2 * 1.01, 17)[1] - gy for s in (-1, 1))
        y0, y1 = max(0, int(y0) // 512 * 512), min(65536, int(y1) // 512 * 512 + 512)

        def band(r):
            lo, hi = offsets[r : r + 512].min(), (offsets + counts)[r : r + 512].max()
            raw = get(src.url, {"Range": f"bytes={lo}-{hi - 1}"})
            rows = [np.cumsum(np.frombuffer(zlib.decompress(raw[o - lo : o - lo + c]), np.uint8), dtype=np.uint8)
                    for o, c in zip(offsets[r : r + 512], counts[r : r + 512])]
            a = np.stack(rows).astype(np.float32)
            a[a > 120] = 0
            b = a.reshape(64, 8, 8192, 8)
            total = b.sum((1, 3))
            dominant = (b * b).sum((1, 3)) / np.maximum(total, 1e-3)
            return ((b > 3).mean((1, 3)) * 255).astype(np.uint8), np.clip(dominant * 4, 0, 255).astype(np.uint8)

        with ThreadPoolExecutor(5) as pool:
            parts = list(pool.map(band, range(y0, y1, 512)))
        out.parent.mkdir(parents=True, exist_ok=True)
        np.savez_compressed(out, cover=np.concatenate([p[0] for p in parts]),
                            height4=np.concatenate([p[1] for p in parts]), gx14=gx // 8, gy14=(gy + y0) // 8)
        print("canopy", q, y0, y1, flush=True)


def nhd():
    w, n = f.world_to_lonlat(-41_000, -41_000)
    e, s = f.world_to_lonlat(41_000, 41_000)
    for layer, name in ((12, "waterbody"), (9, "area"), (2, "line"), (6, "flowline")):
        p = f.CACHE / "nhd" / f"{name}.geojson"
        if p.exists():
            continue
        feats, offset = [], 0
        while True:
            q = urllib.parse.urlencode(
                dict(where="1=1", geometry=f"{w},{s},{e},{n}", geometryType="esriGeometryEnvelope",
                     inSR=4326, outSR=4326, outFields="*", f="geojson", resultOffset=offset,
                     resultRecordCount=1000, orderByFields="OBJECTID"))
            page = json.loads(get(NHD.format(layer=layer) + "?" + q))
            got = page.get("features", [])
            if "features" not in page:
                raise RuntimeError(f"NHD {name}: {page}")
            feats += got
            offset += len(got)
            if not got or not (page.get("exceededTransferLimit") or page.get("properties", {}).get("exceededTransferLimit") or len(got) >= 1000):
                break
        save(p, json.dumps({"type": "FeatureCollection", "features": feats}).encode())
        print("nhd", name, len(feats), flush=True)


def main():
    for t in ("N48W126", "N45W126"):
        p = f.CACHE / "worldcover" / f"{t}.tif"
        if not p.exists():
            save(p, get(COVER.format(t=t)))
    jobs = {
        "worldcover": lambda: None,  # fetched above; enough for grassland.py
        "lidar_play": lambda: raster("lidar_play", LIDAR, 20_600, 4, 6),
        "lidar_world": lambda: raster("lidar_world", LIDAR, 40_960, 16, 6),
        "seabed": lambda: raster("seabed", SEABED, 40_960, 16, 4),
        "sat": lambda: tiles("sat", SAT, 13, 80_500, "jpg"),
        "naip": lambda: tiles("naip", NAIP, 13, 80_500, "jpg"),
        "naip_play": lambda: tiles("naip", NAIP, 14, 41_400, "jpg"),
        "canopy": canopy,
        "nhd": nhd,
    }
    for name in sys.argv[1:] or jobs:
        jobs[name]()


if __name__ == "__main__":
    main()

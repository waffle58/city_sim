"""Bakes mapssources/presets/cape_flattery.csmap. Run fetch.py once first.

Usage: python tools/mapbake/bake.py [--from terrain|hydro|roads|cover] [--out FILE]
Each stage's result is kept in cache/, so --from reuses everything before that stage.
"""
import argparse
import pickle
import time

import cv2
import numpy as np

import carve
import cover
import csmap
import frame as f
import grassland
import grid as g
import hydro
import roads
import seafloor
import terrain

STAGES = ["terrain", "hydro", "roads", "cover"]


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--from", dest="start", choices=STAGES, default="terrain")
    ap.add_argument("--out", default=str(f.SRC / "presets" / "cape_flattery.csmap"))
    args = ap.parse_args()
    cv2.setNumThreads(5)
    began = time.time()

    def stage(name, run):
        path = f.CACHE / f"stage_{name}.pkl"
        if STAGES.index(name) < STAGES.index(args.start) and path.exists():
            return pickle.loads(path.read_bytes())
        print(f"{name}", flush=True)
        t = time.time()
        result = run()
        path.write_bytes(pickle.dumps(result, 4))
        print(f"  {time.time() - t:.0f} s", flush=True)
        return result

    land = stage("terrain", terrain.bake)
    water = stage("hydro", lambda: hydro.bake(land))
    lake4 = hydro.lake_raster(land["lakes"], g.PLAY4)
    levels = np.array([0] + [l["surface"] for l in land["lakes"]], np.float32)[lake4]
    ways = stage("roads", lambda: roads.bake(land, water, lake4 > 0, levels))

    z8 = land["z8"].copy()
    carve.roads(z8, g.PLAY8, ways)
    carve.rivers(z8, g.PLAY8, water, (land["z8"] < 0) | (hydro.lake_raster(land["lakes"], g.PLAY8) > 0))
    z16 = land["z16"].copy()
    far = [r for r in water if np.abs(r["pts"][:, :2]).max() > 20_000]
    carve.rivers(z16, g.WORLD16, far, (z16 < 0) | (hydro.lake_raster(land["lakes"], g.WORLD16) > 0), min_half=13.0)
    z32 = g.resample(z16, g.WORLD16, g.WORLD32)
    near = g.resample(z8, g.PLAY8, g.WORLD32)
    edge = np.abs(g.WORLD32.coords())
    edge = np.maximum(edge[:, None], edge[None, :])
    w = 1 - g.smoothstep(20_100, 20_480, edge)
    z32 = near * w + z32 * (1 - w)

    colr, col1, mask = stage("cover", lambda: cover.bake(z8, z32, land, water))
    bare = f.CACHE / "before_grassland.csmap"
    csmap.write(bare, f.SEA_Y, [
        ("HGT0", csmap.heights(z8, g.PLAY8, f.SEA_Y)),
        ("HGT1", csmap.heights(z32, g.WORLD32, f.SEA_Y)),
        ("COLR", csmap.raster(colr, g.COLR)),
        ("COL1", csmap.raster(col1, g.MASK)),
        ("MASK", csmap.raster(mask, g.MASK)),
        ("RIVR", csmap.rivers(water, f.SEA_Y)),
        ("LAKE", csmap.lakes(land["lakes"], f.SEA_Y)),
        ("ROAD", csmap.roads(ways, f.SEA_Y)),
    ])
    print("grassland", flush=True)
    grassy = f.CACHE / "before_seafloor.csmap"
    grassland.treat(bare, grassy)
    print("seafloor", flush=True)
    seafloor.treat(grassy, args.out)
    print(f"wrote {args.out} in {time.time() - began:.0f} s")


if __name__ == "__main__":
    main()

"""usage: pack_foliage.py <cache dir>   Foliage and bark layers -> foliage_albedo.raw, foliage_normal.raw."""
import os
import sys
from concurrent.futures import ThreadPoolExecutor

sys.path.append(os.path.dirname(os.path.abspath(__file__)))
import mips

LAYERS = ["spruce", "hemlock", "douglas", "alder", "young", "dead",
          "bark_spruce", "bark_hemlock", "bark_douglas", "bark_alder", "bark_snag"]
cache = sys.argv[1]


def albedo(name):
    return mips.chain(mips.load(f"{cache}/foliage_{name}_albedo.png"), True, None if name.startswith("bark") else (2, 2))


def normal(name):
    return mips.chain(mips.load(f"{cache}/foliage_{name}_normal.png"), False)


with ThreadPoolExecutor(4) as pool:
    mips.write(f"{cache}/foliage_albedo.raw", 2048, 2048, list(pool.map(albedo, LAYERS)))
    mips.write(f"{cache}/foliage_normal.raw", 2048, 2048, list(pool.map(normal, LAYERS)))

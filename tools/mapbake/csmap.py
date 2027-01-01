"""Reads and writes the version 2 `.csmap` container described in docs/ARCHITECTURE.md."""
import os
import struct
from pathlib import Path

import numpy as np

MAGIC = b"CSMAP\0\x02\0"
MAP_ID = 0x43415045_464C4154


def _text(s):
    raw = s.encode("utf-8")
    return struct.pack("<H", len(raw)) + raw


def heights(z, grid, sea_y):
    """Height layer. Two decimals of offset and a scale fine enough for centimetre steps."""
    y = z + sea_y
    offset = float(np.floor(y.min()))
    scale = float(np.ceil((y.max() - offset) / 65000 * 1e5) / 1e5)
    data = np.round((y - offset) / scale).astype("<u2")
    return struct.pack("<fffIIff", grid.origin, grid.origin, grid.spacing, grid.side, grid.side, offset, scale) + data.tobytes()


def raster(a, grid):
    return struct.pack("<fffI", grid.origin, grid.origin, grid.spacing, grid.side) + a.tobytes()


def rivers(items, sea_y):
    out = [struct.pack("<I", len(items))]
    for r in items:
        p = r["pts"].copy()
        p[:, 2] += sea_y
        out.append(_text(r["name"]) + struct.pack("<BI", r["kind"], len(p)) + p.astype("<f4").tobytes())
    return b"".join(out)


def lakes(items, sea_y):
    out = [struct.pack("<I", len(items))]
    for l in items:
        out.append(_text(l["name"]) + struct.pack("<ffI", l["surface"] + sea_y, l["max_depth"], len(l["rings"])))
        for ring in l["rings"]:
            out.append(struct.pack("<I", len(ring)) + ring.astype("<f4").tobytes())
    return b"".join(out)


def roads(items, sea_y):
    out = [struct.pack("<I", len(items))]
    for r in items:
        p = r["pts"] + [0, sea_y, 0]
        out.append(_text(r["name"]) + struct.pack("<BBfI", r["cls"], r["bridge"], r["width"], len(p)) + p.astype("<f4").tobytes())
    return b"".join(out)


def write(path, sea_y, sections, map_id=MAP_ID):
    path = Path(path)
    tmp = path.with_suffix(".csmap.tmp")
    with open(tmp, "wb") as fh:
        fh.write(MAGIC + struct.pack("<QfI", map_id, sea_y, len(sections)))
        for tag, payload in sections:
            fh.write(tag.encode("ascii") + struct.pack("<IQ", 0, len(payload)))
            fh.write(payload)
    os.replace(tmp, path)


class _Cursor:
    def __init__(self, buf):
        self.buf, self.at = buf, 0

    def take(self, fmt):
        v = struct.unpack_from("<" + fmt, self.buf, self.at)
        self.at += struct.calcsize("<" + fmt)
        return v if len(v) > 1 else v[0]

    def text(self):
        n = self.take("H")
        self.at += n
        return bytes(self.buf[self.at - n : self.at]).decode("utf-8")

    def array(self, dtype, *shape):
        n = int(np.prod(shape))
        a = np.frombuffer(self.buf, dtype, n, self.at).reshape(shape)
        self.at += a.nbytes
        return a


def sections(path):
    """Every section's undecoded payload by tag, in file order."""
    buf = memoryview(Path(path).read_bytes())
    at, out = 24, {}
    for _ in range(struct.unpack_from("<I", buf, 20)[0]):
        tag = bytes(buf[at : at + 4]).decode("ascii")
        length = struct.unpack_from("<Q", buf, at + 8)[0]
        out[tag] = bytes(buf[at + 16 : at + 16 + length])
        at += 16 + length
    return out


def read(path):
    """Every section decoded to numpy. Raises if any payload length disagrees with its content."""
    buf = memoryview(Path(path).read_bytes())
    if bytes(buf[:8]) != MAGIC:
        raise ValueError("not a version 2 csmap")
    head = _Cursor(buf)
    head.at = 8
    map_id, sea, count = head.take("QfI")
    out = dict(id=map_id, sea=sea)
    for _ in range(count):
        tag = bytes(buf[head.at : head.at + 4]).decode("ascii")
        head.at += 4
        reserved, length = head.take("IQ")
        c = _Cursor(buf[head.at : head.at + length])
        head.at += length
        if tag.startswith("HGT"):
            ox, oz, sp, cols, rows, off, scale = c.take("fffIIff")
            out[tag] = dict(ox=ox, oz=oz, spacing=sp, off=off, scale=scale, raw=c.array("<u2", rows, cols))
        elif tag in ("COLR", "COL1", "MASK"):
            ox, oz, sp, side = c.take("fffI")
            out[tag] = dict(ox=ox, oz=oz, spacing=sp, data=c.array("u1", side, side, 4 if tag == "MASK" else 3))
        elif tag == "RIVR":
            out[tag] = []
            for _ in range(c.take("I")):
                name = c.text()
                kind, n = c.take("BI")
                out[tag].append(dict(name=name, kind=kind, pts=c.array("<f4", n, 6)))
        elif tag == "LAKE":
            out[tag] = []
            for _ in range(c.take("I")):
                name = c.text()
                surface, deep, rings = c.take("ffI")
                out[tag].append(dict(name=name, surface=surface, max_depth=deep,
                                     rings=[c.array("<f4", c.take("I"), 2) for _ in range(rings)]))
        elif tag == "ROAD":
            out[tag] = []
            for _ in range(c.take("I")):
                name = c.text()
                cls, bridge, width, n = c.take("BBfI")
                out[tag].append(dict(name=name, cls=cls, bridge=bridge, width=width, pts=c.array("<f4", n, 3)))
        else:
            continue
        if c.at != length or reserved:
            raise ValueError(f"{tag}: {length} bytes declared, {c.at} decoded")
    if head.at != len(buf):
        raise ValueError("trailing bytes")
    return out

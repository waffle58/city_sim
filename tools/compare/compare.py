"""Judge benchmark captures: budgets, visual fault measures, before/after sheets, LOD popping.

  python tools/compare/compare.py report  captures/new [captures/old]
  python tools/compare/compare.py frames  captures/some_dolly_sequence

`report` writes report.md and one sheet per view into the first folder.
`frames` reads numbered PNGs from a slow, steady camera move and lists frames
that changed far more than their neighbours, which is what an LOD pop looks like.
"""
import json
import sys
from pathlib import Path

import cv2
import numpy as np

GPU_BUDGET_MS = 14.0
FRAME_BUDGET_MS = 1000.0 / 60.0
VRAM_BUDGET_MB = 3500.0


def load(path):
    image = cv2.imdecode(np.fromfile(str(path), np.uint8), cv2.IMREAD_COLOR)
    if image is None:
        raise SystemExit(f"cannot read {path}")
    return image


def save(path, image):
    cv2.imencode(path.suffix, image)[1].tofile(str(path))


def repetition(grey):
    """Strongest off-centre autocorrelation peak of fine detail; tiling shows as a high value."""
    h, w = grey.shape
    side = min(h, w, 768)
    patch = grey[h - side:, (w - side) // 2:(w + side) // 2]
    patch = patch - cv2.GaussianBlur(patch, (0, 0), 12)
    patch = patch * np.outer(np.hanning(side), np.hanning(side))
    power = np.abs(np.fft.rfft2(patch)) ** 2
    corr = np.fft.fftshift(np.fft.irfft2(power, s=patch.shape))
    corr /= max(corr.max(), 1e-9)
    c = side // 2
    yy, xx = np.ogrid[:side, :side]
    r = np.hypot(yy - c, xx - c)
    return float(corr[(r > 24) & (r < side * 0.4)].max())


def measures(image):
    small = cv2.resize(image, (1280, 720), interpolation=cv2.INTER_AREA)
    lab = cv2.cvtColor(small.astype(np.float32) / 255, cv2.COLOR_BGR2LAB)
    hsv = cv2.cvtColor(small, cv2.COLOR_BGR2HSV)
    light = lab[..., 0]
    detail = np.abs(light - cv2.GaussianBlur(light, (0, 0), 2))
    block = cv2.resize(detail, (32, 18), interpolation=cv2.INTER_AREA)
    return {
        "flat_area": float((block < 0.35).mean()),
        "detail": float(detail.mean()),
        "contrast": float(np.percentile(light, 95) - np.percentile(light, 5)),
        "saturation": float(hsv[..., 1].mean() / 255),
        "near_black": float((light < 4).mean()),
        "clipped": float((small.min(axis=2) > 250).mean()),
        "repetition": repetition(light),
    }


def image_warnings(m):
    """Hints about where to look, not pass or fail: open sea and sky are legitimately flat."""
    notes = []
    if m["flat_area"] > 0.45:
        notes.append("large featureless areas")
    if m["near_black"] > 0.08:
        notes.append("crushed shadows")
    if m["clipped"] > 0.02:
        notes.append("blown highlights")
    if m["repetition"] > 0.30:
        notes.append("possible texture tiling")
    if m["contrast"] < 25:
        notes.append("washed out")
    if m["saturation"] > 0.55:
        notes.append("oversaturated")
    return notes


def find(stats, *names):
    """First number stored under any of the names, one level deep included."""
    for name in names:
        value = stats
        for part in name.split("."):
            value = value.get(part) if isinstance(value, dict) else None
        if isinstance(value, (int, float)):
            return float(value)
    return None


def view_stats(folder):
    path = folder / "stats.json"
    if not path.exists():
        return {}
    data = json.loads(path.read_text(encoding="utf-8"))
    views = data.get("views", data)
    if isinstance(views, list):
        views = {v["name"]: v for v in views}
    return {k: v for k, v in views.items() if isinstance(v, dict)}


def fmt(value, digits=1):
    return "-" if value is None else f"{value:.{digits}f}"


def report(new, old=None):
    stats, before = view_stats(new), view_stats(old) if old else {}
    shots = sorted(p for p in new.glob("*.png") if not p.stem.startswith("sheet_"))
    if not shots:
        raise SystemExit(f"no captures in {new}")
    lines = [f"# {new.name}" + (f" against {old.name}" if old else ""), "",
             "| View | fps | GPU ms | p99 ms | VRAM MB | Budget | Look at |", "|---|---|---|---|---|---|---|"]
    failures = 0
    detail = ["", "| View | " + " | ".join(measures(load(shots[0]))) + " |", "|---" * 8 + "|"]
    for shot in shots:
        image, s = load(shot), stats.get(shot.stem, {})
        m = measures(image)
        gpu = find(s, "gpu_ms.mean", "gpu_ms_mean", "gpu_ms")
        fps = find(s, "fps.mean", "fps_mean", "fps")
        p99 = find(s, "frame_ms.p99", "frame_ms_p99", "p99_ms")
        vram = find(s, "vram_mb", "video_mem_mb", "vram.mean")
        broken = [name for name, value, limit in
                  (("GPU", gpu, GPU_BUDGET_MS), ("VRAM", vram, VRAM_BUDGET_MB)) if value and value > limit]
        if fps is not None and fps < 1000.0 / FRAME_BUDGET_MS:
            broken.append("fps")
        verdict = "no data" if gpu is None and fps is None else "over: " + ", ".join(broken) if broken else "ok"
        failures += bool(broken)
        old_gpu = find(before.get(shot.stem, {}), "gpu_ms.mean", "gpu_ms_mean", "gpu_ms")
        change = f" ({gpu - old_gpu:+.1f})" if gpu is not None and old_gpu is not None else ""
        lines.append(f"| {shot.stem} | {fmt(fps, 0)} | {fmt(gpu)}{change} | {fmt(p99)} | {fmt(vram, 0)} | {verdict} | {', '.join(image_warnings(m)) or '-'} |")
        detail.append(f"| {shot.stem} | " + " | ".join(f"{v:.2f}" for v in m.values()) + " |")
        other = old / shot.name if old else None
        if other and other.exists():
            pair = [cv2.resize(load(p), (960, 540), interpolation=cv2.INTER_AREA) for p in (other, shot)]
            save(new / f"sheet_{shot.stem}.jpg", np.hstack(pair))
    text = "\n".join(lines + detail) + "\n"
    (new / "report.md").write_text(text, encoding="utf-8")
    print(text)
    return 1 if failures else 0


def frames(folder):
    paths = sorted(folder.glob("*.png"))
    if len(paths) < 8:
        raise SystemExit("need at least 8 frames")
    grey = [cv2.resize(cv2.cvtColor(load(p), cv2.COLOR_BGR2GRAY), (960, 540), interpolation=cv2.INTER_AREA) for p in paths]
    change = []
    for a, b in zip(grey, grey[1:]):
        flow = cv2.calcOpticalFlowFarneback(b, a, None, 0.5, 3, 21, 2, 5, 1.1, 0)
        gy, gx = np.mgrid[0:540, 0:960].astype(np.float32)
        moved = cv2.remap(a, gx + flow[..., 0], gy + flow[..., 1], cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE)
        error = np.abs(moved.astype(np.float32) - b)
        # Pops are local, so score the worst blocks instead of the whole picture.
        blocks = cv2.resize(error, (48, 27), interpolation=cv2.INTER_AREA)
        change.append(float(np.sort(blocks.ravel())[-26:].mean()))
    change = np.array(change)
    typical = np.median(change)
    spread = max(np.median(np.abs(change - typical)) * 1.4826, 0.15)
    pops = [(paths[i + 1].name, float((v - typical) / spread)) for i, v in enumerate(change) if v > typical + 6 * spread]
    print(f"{len(paths)} frames, typical change {typical:.2f}, pops: {len(pops)}")
    for name, score in pops:
        print(f"  {name}: {score:.0f} deviations above normal")
    return 1 if pops else 0


if __name__ == "__main__":
    args = sys.argv[1:]
    if len(args) in (2, 3) and args[0] == "report":
        sys.exit(report(*map(Path, args[1:])))
    if len(args) == 2 and args[0] == "frames":
        sys.exit(frames(Path(args[1])))
    sys.exit(__doc__)

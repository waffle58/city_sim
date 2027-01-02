"""Overview of the designated highways: python docs/planning/m2/overview.py"""
import sys
from pathlib import Path
import cv2, numpy as np
REPO = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(REPO / "tools"), str(REPO / "tools/mapbake")]
import csmap
m = csmap.read(str(REPO / "mapssources/presets/cape_flattery.csmap"))
h = m["HGT1"]; W = 1000; half = 22000.0; s = W / (2 * half)
ax = ((np.arange(W) + .5) / s - half).astype(np.float32)
mx, mz = np.meshgrid((ax - h["ox"]) / h["spacing"], (ax - h["oz"]) / h["spacing"])
y = cv2.remap((h["off"] + h["raw"].astype(np.float32) * h["scale"]).astype(np.float32), mx.astype(np.float32), mz.astype(np.float32), cv2.INTER_AREA) - m["sea"]
img = np.where(y[..., None] < 0, (205, 170, 140), np.clip(225 - y[..., None] * .2, 110, 225) * np.array([.9, 1, .93])).astype(np.uint8)
px = lambda a: np.round((np.asarray(a)[:, [0, 2]] + half) * s).astype(np.int32)
two = {("State Highway 112", 1), ("Bayview Avenue", 1), ("Fort Street", 1), ("3rd Avenue", 1), ("Makah Passage", 3), ("Makah Passage Road", 3), ("Sekiu River Road", 3)}
for r in m["ROAD"]:
    p = r["pts"]; k = (r["name"], r["cls"])
    if k in two:
        cv2.polylines(img, [px(p)], False, (200, 90, 20), 2, cv2.LINE_AA)
        q = p[p[:, 0] > 17455] if k[0] == "State Highway 112" else []
        if len(q) > 1: cv2.polylines(img, [px(q)], False, (30, 30, 210), 4, cv2.LINE_AA)
    elif k == ("Hoko Ozette Road", 2): cv2.polylines(img, [px(p)], False, (30, 30, 210), 4, cv2.LINE_AA)
e = lambda v: int((v + half) * s)
cv2.rectangle(img, (e(-20000), e(-20000)), (e(20000), e(20000)), (40, 40, 40), 1)
t = lambda a, x, z: (cv2.putText(img, a, (e(x), e(z)), 0, .5, (255,) * 3, 4, 16), cv2.putText(img, a, (e(x), e(z)), 0, .5, (30,) * 3, 1, 16))
for z in (-4417, -2349): cv2.circle(img, (e(19980), e(z)), 8, (0, 200, 255), 3)
t("Exits: SR 112 (2+2), Hoko Ozette (2+2)", 7500, -7800 - 1500); t("Hoko Ozette Road, divided 2+2", 3500, 13500)
t("Makah Passage / Sekiu River Road, 2 lanes", 1500, -500); t("SR 112, 2 lanes", 8000, -13000)
cv2.imwrite(str(Path(__file__).with_name("overview.png")), img)

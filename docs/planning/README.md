# Planning sheets

A developer aid for agreeing on roads and the start area. Not an in-game map.

| Sheet | Covers | Grid | Contours |
|---|---|---|---|
| `start.png` | 7 km around the start area, 2.5 m/px | 500 m | 10 / 50 m |
| `overview.png` | the whole 40 km, 14 m/px | 2000 m | 50 / 250 m |

Labels are game metres: x grows east, z grows south. Magenta marks the current start area and its spur road.

`start_proposed.png` is the proposed new start area (flat pad, spur, cleared ground) for the owner to confirm or mark a copy of
(read it back with `--sheet start_proposed`).

## Marking up

1. Copy a sheet, for example to `start_marked.png`.
2. Draw new roads in **pure red** and the start area as a **pure yellow** circle (outline or filled). Use a solid brush about 5 px wide or more.
3. Save as PNG at the original size (no crop, no resize, no JPEG).
4. Read the marks back:

```
python tools/plan_sheet.py read docs/planning/start_marked.png --sheet start
```

The output is JSON: `new_roads` (polylines of `[x, z]`) and `start_areas` (`x`, `z`, `radius`). Roads that cross or branch come back as several polylines.

## Re-rendering

```
python tools/plan_sheet.py render
python tools/plan_sheet.py render --center 6000 -13000 --size 3000 --name neah_detail
```

For a custom sheet pass `--sheet neah_detail` to `read`. Re-rendering a sheet overwrites it, not your marked copy.

`start_area.json` holds the start area the game picks on the shipped map (40 km buildable). The script does not recompute it: update it if `crates/sim/src/highways/start.rs` or the map changes.

All data comes from `mapssources/presets/cape_flattery.csmap`. No satellite imagery is included.

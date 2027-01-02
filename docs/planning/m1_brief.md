# M1 brief: start area in the Waatch valley

Owner-accepted sheet: `start_proposed.png`. After M2 (it makes the valley road, `Makah Passage`, a highway). New cities only.
Coordinates are (x, z) game metres, read off the sheet (about +-10 m).

## Shape
| Item | Points |
|---|---|
| Pad, about 420 x 230 m | (-1750,-12315) (-1680,-12420) (-1520,-12460) (-1360,-12440) (-1330,-12320) (-1430,-12250) (-1610,-12230) |
| Clearing | (-1870,-12310) (-1760,-12440) (-1605,-12520) (-1385,-12560) (-1245,-12470) (-1230,-12300) (-1355,-12200) (-1565,-12170) (-1760,-12190) |
| Spur, about 300 m | highway near (-1500,-12630), then (-1520,-12390), end (-1540,-12340) |

* Level: `sea_level + 4.0` everywhere inside the pad (the floor is about 2 m), so it stays dry. Replaces the 0.95 weight.
* Blend: 70 m outside the pad edge, by distance to the polygon, smoothstep down to natural ground. It must not reach the highway or river.
* Beach road and highway: untouched.

## Data
New `crates/sim/src/highways/start_cape.json`, read with `include_str!` and serde:
`{"level_above_sea":4.0,"blend":70.0,"centre":[-1550,-12340],"radius":90,"pad":[[x,z],...],"clear":[[x,z],...],"spur":[[x,z],...]}`

## Files
* `highways/start.rs`: use the data when all its points are on the map and a highway segment lies within 40 m of `spur[0]`.
  Otherwise keep the present `best_site` search (other maps, tests). Never a half-built start.
  * `level_patch`: polygon version, same `natural_raw_at` and `apply_edit(PlayerBrush(PAD_STROKE))`. Heights are in `HEIGHT_UNIT`.
  * Spur: `split_segment` (`roads/split.rs`) at the nearest highway point, then the existing `Rural Road` through `spur`.
    Level the ground first. If the segment fails, report it; do not ignore the error.
  * `start_area = [centre, radius]`: same format, so save, bridge and camera need no change.
* `forest.rs`: new method that marks every natural stem inside `clear` as felled, with no undo entry. Do not reuse `fell()`:
  it skips stems on bare cover, which would leave that ground unmarked. Felled stems already save and show in the distance.
  `build` needs the forest passed in from `sim.rs` `spawn_map_highways`.
* `godot/world/vegetation/scatter.gd` (and `meadow.gd` if needed): no rocks, logs or driftwood inside the clearing. Check what
  the `felled` value does there now (near line 334); cleared ground may still get junk. Grass stays.
* `docs/planning/start_area.json`: new centre, `from` = spur[0], plus both polygons.
  `tools/plan_sheet.py` (lines 112-116): draw polygons instead of the circle.
* Not in M1: `tools/mapbake/grassland.py` `START` still points at the old site (6179,-12842). Changing it means a map rebake;
  leave it for the next grassland bake.

## Tests
* `cargo test`, on the cape map: pad points all at sea + 4 m (+-0.1); ground beyond the blend unchanged; spur is one road from
  a highway node to the end point; no standing natural stem inside `clear`; highway and beach road geometry unchanged;
  two new worlds give identical results; save and load keeps ground, felled stems and `start_area`. A map without the
  anchor road still gets the searched start.
* `godot/dev/tests/highway_test.gd`: start within 5 m of (-1550,-12340), ground above sea + 3 m, existing flatness checks,
  also at +-150 m east and west. Run off-screen.

## Pictures (`docs/planning/m1/`)
* The opening camera view: pad framed (`main.gd` jumps to 600 m; adjust only if the pad or spur is cut off).
* From north, south, east and west, low enough to judge the blended edges and the tree line.
* One close view of the spur junction and one of the spur end on the pad: no step, no ground through the road.
* Ground level on the pad: no junk, no trees. Redone `start.png` and `overview.png` sheets.
* Add a `start_waatch` view to `godot/dev/views.json`; compare GPU time with `start_meadows`.

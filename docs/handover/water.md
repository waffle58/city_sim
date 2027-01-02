# Water handover

Role: `world-builder` (opus). Owns `godot/world/water/`, `crates/sim/src/lakes.rs`, `flow.rs`, `crates/bridge/src/api/lakes.rs`, `crates/bridge/src/render/water.rs`.

## Done

* Sea, lakes, rivers and streams drawn, with surf, foam, depth colour and stochastic sampling against tiling.
* Player lakes: create, remove, preview, save and reload, refill after terrain edits, drain through a dug outlet, return on undo.
* Flow data for all water: `get_water_flow(x, z)`. Rivers and lakes are drawn with the same formulas.

## Rivers, creeks and canals tool (beta)

* Tool: `godot/tools/river_tool.gd` (draw, remove, look for a river), options in `godot/ui/river_options.gd`
  (ready sizes Creek 3 m, Stream 8 m, River 30 m, Wide 70 m; width and depth).
* Sim: `crates/sim/src/rivers.rs`, bridge `crates/bridge/src/api/rivers.rs`. Rivers are saved in `terrain/data.json`
  as `rivers` (save version 25); the dug bed is a terrain edit with the source `River`. Old saves have none.
* Test: `tools/dev.sh godot res://dev/tests/river_test.tscn` (digs a dry route and checks what shows).
* Limits: lakes and rivers cannot be edited after placing (remove and redo). Steep rivers look solid white, and banks
  can show a hard foam edge. Roads drawn later ignore water.
* Not done: ponds, dams, wetlands, shore reshaping, drain and fill, water underground or pooling in low ground.
  Dams and real water movement have only data.

## Not done, in suggested order

1. **Water tool rest.** The items in "Limits" and the list above. Lakes work through the lake tool (`api/lakes.rs`, `godot/tools/lake_tool.gd`, test `lake_test.tscn`).
2. **Water flow view** (arrows or streaks, next to a wind view). `get_water_flow` gives all it needs.
3. Beach: too few foam lines, hard sand edge (CRITIQUE.md item 2). Change `surf_foam()` in `water_open.gdshader`; the dark wet sand is in `terrain.gdshader`.
4. River gravel bars and Ozette's three islands (CRITIQUE.md item 3). Both need ground above the water, so the map bake or height data, not the shader.
5. Cliff foam collar is thinner than the 5-20 m target. Sheltered bays get the same surf as open coast; that needs an exposure map.
6. Lakes reflect only the sky. No underwater look, caustics or parallax (the user asked for cheap ones).
7. Dams, sewage and real water movement: only the data exists.

## Not checked

* Benchmark after the last shader change (lake currents, slower river banks). Before it, water cost about 0.2-1.1 ms of its 1.5 ms. Rerun `ozette_lake`, `hoko_river_close`, `coast_cliffs`.
* Motion. Everything was judged from stills.
* Draining in the running game. The test's dig only widened the lake. Draining is covered by a unit test.
* Lakes crossed by rivers or behind a dam in the running game. Ports have a unit test only.
* Speed for very large lakes. Measured: search 18 ms for a 0.35 km2 hollow, preview 0.5 ms, refill 1.4 ms. The limit is 3 km2.

## How it works

* `water_renderer.gd`: one sea disc that follows the camera; map water uploaded 24 meshes a frame; player lakes rebuilt when `get_player_lakes_revision()` changes.
* Shaders are premultiplied: the surface adds its light and lets the ground through by `1 - ALPHA`. Depth is `surface - terrain_height()`, not the depth buffer.
* Draw order: lakes (-1), sea (0), rivers (1). Lakes write depth, so the sea plane below a deep lake is not shaded.
* `lakes.rs`: `Hollow` searches outwards from a spot, lowest ground first, until water escapes; that level is the spill level. Only id, spot and level are saved (`TerrainSaveData.lakes`, optional in old saves). The shape is always worked out again.
* `WorldRender::sync` calls `refresh_lakes()` when no terrain stroke is active. Lake changes touch terrain chunks, so trees and ground paint update by themselves.
* `flow.rs`: river index by 64 m cells, built on a worker at load. `Port` = river entering (+) or leaving (-) a lake.

## Contracts with other lanes

* Terrain: needs `terrain_height(xz)` and `terrain_normal(xz)` from `terrain_clipmap.gdshaderinc`, in fragment shaders too.
* Foliage and terrain: `Terrain::paint` marks lakes as cleared ground (control A), player lakes included. Use it, not `Ground::paint`.
* Camera: `camera_rig.gd` `surface_height()` asks `get_lake_surface`.
* Undo of a lake is `remove_lake`, or `create_lake` with the same values.

## Pitfalls

* `across()` and `lake_current()` in `flow.rs` are copied in the two shaders. Change both sides.
* `crates/sim` is edition 2021: no let chains.
* The lake shader takes at most 8 ports per lake, the largest ones.
* If Godot says a lake function does not exist, the DLL is old: run `tools/dev.sh build`.
* Runs wait for one shared lock, so start them in the background when other agents work.

## How to check

* `cargo test -p sim --release -- lakes:: flow::`
* `tools/dev.sh godot res://dev/tests/lake_test.tscn` prints `0 failures`; pictures in `captures/tests/lake_*.png`.
* `tools/dev.sh godot res://dev/bench.tscn -- --label=water --views=coast_cliffs,beach_hobuck,hoko_river_close,ozette_lake --no-fly --time=14.0`

## Session: beach, underwater, god rays

* Done: 2-3 bent, lacy foam lines (`surf_foam()`); run-up film, ragged foam edge and soaked/damp sand band (`terrain.gdshader`, sand block).
* Done: underwater view (`underwater.gdshader`, added by `water_renderer.gd`, surface from below in `water_open.gdshader`). The camera rig keeps the eye 3 m above water, so play never reaches it; only scripted cameras do.
* Done: god rays (`world/sky/god_rays.gdshader`, `sky.gd`), off with `Quality.god_rays` (Low preset: off). No settings-menu toggle yet (UI lane). They need a clear or broken sky.
* Check: `tools/dev.sh godot res://dev/tests/water_look.tscn`, pictures in `captures/water_look/`. Takes over 3 minutes.
* Item 3 under "Not done" and the underwater part of item 6 are covered by the above.

## Session: surf and underwater (graphics2)

* Breakers now vary along the shore and the cliff collar is wider (`surf_foam()`); wet sand is darker and wider (`terrain.gdshader`). The cliff collar is still thin in `coast_cliffs`. Surf was not watched in movement.
* `underwater.gdshader`: visible bed with caustics, uneven shafts, a surface from below, daylight from `canopy_sun`. New view `underwater` in `views.json`, 6.1 ms. Night not looked at.

## Session: darker ocean

* The sea has its own colours and `face_lean`, set on `open_sea` in `water_renderer.gd` `setup()`. Lakes and rivers keep theirs,
  and `face_lean` is 0 in the shader, so lakes draw as before. Tune the sea there, not in `water_common.gdshaderinc`.
* `deep_color` (0.065, 0.17, 0.165) is about 2 % reflectance, an estimate for green coastal water, not a measured value.
  `shallow_color` (0.21, 0.36, 0.35) keeps the shallows lighter.
* `face_lean` 0.16 (`water_open.gdshader`): beyond 40-1500 m the normal leans to the eye, as distant waves hide their backs. The
  sea then mirrors less sky, the horizon line is dark and the sun's glitter is wider.
* Checked at 8, 10, 14, 17 and 19 h clear, 11 h broken, 14 h overcast. Mean colour of the same water before and after (sRGB):

| View, 14 h | Clear | Overcast |
|---|---|---|
| `ocean_high` | 67 117 135 to 23 66 77 | 74 103 114 to 51 71 74 |
| `coast_cliffs` | 69 120 138 to 39 85 103 | 76 106 117 to 62 83 88 |
| `ozette_lake` | 67 103 114, same | 65 88 92, same |
| `hoko_river_close` | 144 148 132, same | 110 121 109, same |

* Still light at 8 h (`ocean_high` 95 130 153 to 84 116 138): that is the morning mist in `sky.gd`, which lies over the sea until 11 h.
  Less mist would change the land and lakes too, so it was left.
* Pictures: `docs/planning/ocean/`. Not checked: motion, the Low and High presets, player lakes (they use the same lake material).

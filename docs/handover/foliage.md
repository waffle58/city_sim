# Hand-over: foliage and scatter

State on 2027-01-01. What exists, costs and open points: [../FOLIAGE.md](../FOLIAGE.md). Nothing here is committed by this lane.

## Last step: light through the canopy, plants off roads
* `world/sky/canopy_light.gdshaderinc`: one picture of round gaps (`canopy_gaps`, drawn by `sky.gd` at start), fixed in a plane at 560 m and swayed by the wind. Tree shadow casters leave out what lies on a beam (`sun_gap()`), so spots fall on ground, bark and leaves alike. Trees and terrain add scattered light (`canopy_glow()` times the global `canopy_sun`) and trade sky light for sun inside a wood (`INSIDE_SKY`, `INSIDE_SUN`).
* `world/sky/god_rays.gdshader` marches the same gaps for beams between the boughs, only with the camera in a wood, under `Quality.god_rays`. `BEAM_AIR` is their strength.
* The default weather is overcast: no spots or beams then, only the scattered light. Use `--weather=clear` in `bench.tscn`. New views: `forest_sunward`, `forest_floor`, `road_sand`, `road_open`, `road_wood`.
* Grass stood on roads wherever the cover mask says sand: `meadow.gdshader` mixed dune grass in after clearing. It now clears last. Plants and dead wood test their whole reach (`plant_ground.gdshaderinc`, reach in INSTANCE_CUSTOM.w), not just their middle.

Left: look at a player-built junction (its rounded corners are wider than the strips in `road_strips()`, `bridge/src/render/mod.rs`) and at undo; dapples watched in movement and at a low sun; Low and High timed again. Then `CRITIQUE.md` 5 to 8, High preset, popping, TAA on High, cloud shadows.

## Before that: cost
Vegetation in `forest_ground` went from 5.6 to 5.0 ms, by eye without a change in still pictures. Left, in order: High preset (14.9 ms), popping watched in movement (trees still dither between tiers; the shadow thinning at 120 and 250 m switches whole), forest interiors (done above).

`dev/foliage_cost.tscn` takes the arguments of `bench.tscn` and prints what each part costs when hidden, with its triangles. Parts cover each other, so they do not add up to the whole.

Learned: terrain sampling in the tree vertex shaders costs nothing measurable. Triangles cost about 1.5 ms per million for impostors. Near tree meshes cost nothing net, as they hide what is behind them.

## Next step: editable scatter
Nothing is written yet and no bridge calls are agreed with the mechanics lane. Proposal, per ARCHITECTURE.md "Editable vegetation and scatter":

1. **Tree ids.** `trees.rs` already has a stable 64-bit seed per stem: `index << 40 | tile_x (20 bits) << 20 | tile_z (20 bits)`. It depends only on the pattern, not on the chunk or on neighbours. Use it as the id. It is not sent to Godot yet: `poll_trees` would add a parallel array per species, in the same order as the 16-float instances (the list is sorted by rank before it is flattened, so sort ids with it).
2. **Scatter ids.** `scatter.gd` seeds `hash(Vector3i(cell.x, cell.y, type))` per cell, so (cell, type, try number `n`) names an instance. Only logs, stumps, boulders and driftwood need one. Changing cell sizes (16 m small, 32 m large), `RULES` densities or the order of random calls changes every id, so freeze them before saves store any.
3. **Edits.** Save per chunk: removed ids, added or moved instances (type, position, yaw, scale). A move is a removal plus an addition. Trees: filter and append in `trees.rs build()`. Mark the region dirty and `_take_edits()` refreshes the chunk.
4. **Ground-cover paint.** Sparse tiles in the save. For drawing, a window texture read through `terrain_cover.gdshaderinc`, so that terrain and meadow follow it together; `_floor()` in `scatter.gd` must follow too.
5. **Start area.** Trees and large scatter must be cleared inside `bridge.get_start_area()` (Vector3: x, z, radius; zero when there is none). Nothing does this yet.

Mechanics owns `crates/sim`, `bridge/src/api` and the tools. Send it one short message with the calls before writing them.

## Contracts
* `take_dirty_regions()` has one consumer, `vegetation_renderer.gd`, which passes regions on to the scatter.
* Tree buffer: 16 floats per instance, 3x4 transform then (tint, phase, height in metres, stand age). For impostors the phase is replaced by the atlas layer.
* `terrain_renderer.gd` has `static var shared` (ground material) and `grid` (mesh). Meadow and canopy read them, so the terrain must be set up before the vegetation.
* Global shader parameters in `project.godot`, set by `sky.gd` each frame: `wind` (xy direction blown towards, z strength 0..1, w metres travelled), `cloud_field`, `cloud_sun`, `cloud_noise`. Include `res://world/sky/weather.gdshaderinc` and call `wind_gust(xz)` and `cloud_light(xz)`; multiply the latter into the albedo. Water, and a wind overlay, should use these.
* Instance data in `tree_mesh.gdshaderinc` is shared by trees and scatter; `TREE_SHADOW` makes it a shadow caster.

## Pitfalls
* `_set_ring()` and `_upload()` pad the array they are given. Passing one array twice drew 1,000 empty instances per cascade, which was much of the old overrun.
* Shadow cost is mostly pixels (layers of cut-out in 2048 px cascades), so keep casters to one texture sample.
* After baking impostors run `dev/bake/bake_hulls.gd`, or cards cut off boughs. `SHRINK_FROM` is in both `scatter.gd` and `tree_mesh.gdshaderinc`.
* A headless run has no texture data: bake with a window (`edit_layer.gd`, `pack_textures.gd`).
* `ground.py` still writes the plain forest floor scans. After running it, run `forest_floor.py` again and put its means into `ground_table.gd` (and the needle colour in `scatter.gd`).
* Single `forest_ground` runs differ by about 0.3 ms. Other agents' edits to sky and roads move the total, so measure with and without vegetation in the same session.
* The lock in `tools/dev.sh` is not a fair queue. With several agents a run can wait minutes; use one run with several views.

## How to check
* `tools/dev.sh godot res://dev/bench.tscn -- --label=x --views=forest_ground,meadow_ground,clearcut_ground,forest_mid,horizon_low --no-fly --seconds=2`. `clearcut_ground` and `meadow_ground` are new views.
* Add `--gpu-profile` before the scene for depth, shadow and opaque pass times.
* `tools/dev.sh godot res://dev/tests/terrain_test.tscn` after touching the terrain or the grid.
* Last pictures: `captures/fol_last/`, before: `captures/fol_base/`.

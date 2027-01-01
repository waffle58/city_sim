# Foliage and scatter

Code: `godot/world/vegetation/`. Asset origins: `godot/assets/vegetation/SOURCES.md`.

## Done
* Trees tiers 0-2: full mesh 0-32 m, reduced 32-120 m, impostors to 2.6 km (half thinned past 1.4 km). Times `Quality.tree_distance`.
* Shadows through the reduced mesh (near) and impostor cards (beyond), both shadow-only.
* Scatter: fern, salal, grasses, needle litter, logs, stumps, boulders, driftwood; forest floor placement replicates the terrain shader's noise (soil, needles, moss, turf).
* Cleared ground: trees excluded by the bridge, scatter sunk by control A.
* Terrain edits: `take_dirty_regions()` is consumed here (only consumer).
* One small asset-include edit: `IMPOSTOR_CARD` macro in `tree_impostor.gdshaderinc`.

## Not done
* Tier 3 canopy: raise ground in `terrain.gdshader` vertex() only (never `terrain_height()`), widen node bounds in `crates/bridge/src/render/nodes.rs`; check with `dev/tests/terrain_test.tscn`.
* Redcedar (use broader yellow hemlock with grey spike for now), shore lean of spruce, clearcut standing trees and log clumps.
* Forest Quality density setting, checks of Low/High presets, flying frame times, popping check.

## Known problems
* Over budget in `forest_ground`: GPU 15.2 ms total (3.1 without vegetation; budget 5 for vegetation). `forest_mid` 8.3 ms (about 3.8 vegetation). `clearcut_mid` 4.6 ms. Cost is near meshes and their shadows (alpha overdraw); scatter is about free.
* Under canopy the picture is very dark (lighting/exposure).
* Needle litter, ring refill and scatter placement cost on the CPU are unmeasured while flying; `clearcut_mid` showed one 55 ms frame in an earlier run.
* Only `forest_ground`, `forest_mid`, `clearcut_mid` looked at.

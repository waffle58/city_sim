# Foliage and scatter

Code: `godot/world/vegetation/`. Asset origins: `godot/assets/vegetation/SOURCES.md`. Hand-over: [handover/foliage.md](handover/foliage.md).

## Done
* Trees: full mesh 0-32 m, reduced 32-100 m, impostors to 2.6 km (half thinned past 1.4 km). Times `Quality.tree_distance`. Mesh rings hold only cells in view.
* Shadows: separate cheap casters. `tree_near_shade.gdshader` (reduced mesh), `tree_far_shade.gdshader` (one card in the atlas frame nearest the light, half the trees past 180 m), `ground_cover_shade.gdshader`. Cut-out test only, no dither; each tree changes tier whole.
* Canopy, tier 3: `canopy.gd` + `canopy.gdshader`, a second skin on the terrain's grid raised to stand height, from the impostors' end to the horizon. It has its own shader, so `terrain.gdshader` and `nodes.rs` are untouched by it. Rivers, roads and clearings are cut out per pixel. Costs 0 to 0.3 ms.
* Meadow: `meadow.gd` + `meadow.gdshader`, grass (turf, meadow, tall, straw) and eight flowers, placed entirely in the vertex shader from the ground under them. Nothing to rebuild after an edit. Flowers: dandelion on worn edges and grassland, daisy, buttercup, seashore lupine by the coast; foxglove, fireweed, pearly everlasting in clearcuts.
* Scatter: fern, salal, needle litter, logs, stumps, boulders, driftwood.
* Ground rules shared by terrain and meadow: `world/terrain/terrain_cover.gdshaderinc`; `scatter.gd` `_floor()` repeats the forest part on the CPU.
* Wind and clouds: `world/sky/weather.gdshaderinc`, filled by `sky.gd`. Cloud shadows on terrain and plants.
* Forest floor textures redrawn without maple leaves and green sprigs: `tools/assets/forest_floor.py`, `dev/bake/edit_layer.gd`.

## Measured (GPU, 1080p, medium)
| View | Total | Note |
|---|---|---|
| `forest_ground` | 8.9 ms | 3.3 without vegetation, so 5.6 against a budget of 5.0. Was 15.2-17.5 |
| `meadow_ground` | 6.8 ms | |
| `forest_mid` | 5.5 ms | before the canopy was added |
| `clearcut_mid` | 3.8 ms | |
| `horizon_low` | 4.5 ms | |
| Flight | 176 fps | worst frame 22 ms, none over 25 ms |

## Not done
* Editable scatter and ground-cover paint (see the hand-over), trees cleared in the start area.
* `forest_ground` still about 0.6 ms over.
* Redcedar, shore lean of spruce, standing trees and log clumps in clearcuts.
* Low and High presets, popping check, wind and cloud motion watched in movement, cloud shadows in clear and overcast weather, canopy at dusk and night.
* Roads, buildings and water do not take cloud shadows yet; water does not read the shared wind.

## Known problems
* Forest interiors are lighter than they were but still dim.
* `dev/bench.tscn` frames near 16 s of the flight spend about 20 ms on the CPU (one chunk or window arriving); not traced.
* Flower choice and heights are from general knowledge, not from `research/`, which has no plant list.

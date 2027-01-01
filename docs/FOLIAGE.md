# Foliage and scatter

Code: `godot/world/vegetation/`. Asset origins: `godot/assets/vegetation/SOURCES.md`. Hand-over: [handover/foliage.md](handover/foliage.md).

## Done
* Trees: full mesh 0-32 m, reduced 32-100 m, impostors to 2.6 km (half thinned past 1.4 km). Times `Quality.tree_distance`. Mesh rings hold only cells in view.
* Impostor cards in chunks within 60 m follow the tree's outline (`impostor_hulls.res`, `impostor_hull.gdshaderinc`); farther chunks use plain quads, as corners cost more than empty pixels there.
* Fern, salal and needles shrink away one by one between 35% and 100% of their range, and the CPU leaves out the ones that are gone (`SHRINKING` in `scatter.gd`).
* Shadows: separate cheap casters. `tree_near_shade.gdshader` (reduced mesh, to 24 m), `tree_far_shade.gdshader` (one card in the atlas frame nearest the light, half the trees past 120 m, a quarter past 250 m), `ground_cover_shade.gdshader`. Cut-out test only, no dither; each tree changes tier whole.
* Canopy, tier 3: `canopy.gd` + `canopy.gdshader`, a second skin on the terrain's grid raised to stand height, from the impostors' end to the horizon. It has its own shader, so `terrain.gdshader` and `nodes.rs` are untouched by it. Rivers, roads and clearings are cut out per pixel. Terrain nodes that lie wholly before its start are dropped on the CPU. Costs up to 0.2 ms.
* Meadow: `meadow.gd` + `meadow.gdshader`, grass (turf, meadow, tall, straw) and eight flowers, placed entirely in the vertex shader from the ground under them. Nothing to rebuild after an edit. Flowers: dandelion on worn edges and grassland, daisy, buttercup, seashore lupine by the coast; foxglove, fireweed, pearly everlasting in clearcuts.
* Scatter: fern, salal, needle litter, logs, stumps, boulders, driftwood.
* Ground rules shared by terrain and meadow: `world/terrain/terrain_cover.gdshaderinc`; `scatter.gd` `_floor()` repeats the forest part on the CPU.
* Wind and clouds: `world/sky/weather.gdshaderinc`, filled by `sky.gd`. Cloud shadows on terrain and plants.
* Light through the canopy: moving sun spots, scattered light and beams from one shared picture of gaps, see the hand-over.
* Forest floor textures redrawn without maple leaves and green sprigs: `tools/assets/forest_floor.py`, `dev/bake/edit_layer.gd`.

## Measured (GPU, 1080p, medium)
| View | Total | Note |
|---|---|---|
| `forest_ground` | 8.4 ms | 5.0 of it vegetation, on budget. Low 5.7, High 14.9 |
| The same with canopy light | 9.1 ms | Overcast. Clear weather with beams 9.9, `forest_sunward` 10.3; Low and High not timed again |
| `meadow_ground` | 6.7 ms | Low 4.2, High 12.0 |
| `forest_mid` | 5.7 ms | Low 3.8, High 9.6 |
| `clearcut_mid` | 3.8 ms | |
| `horizon_low` | 4.5 ms | |
| Flight | 156 fps | worst frame 23 ms, none over 25 ms. Was 176 fps before several lanes changed; not traced |

## Not done
* Editable scatter and ground-cover paint (see the hand-over). Trees are editable, see "Editable vegetation" in ARCHITECTURE.md; undergrowth stays where a wood was felled.
* High preset in `forest_ground` is 13.4 ms (`forest_sunward` 13.5), under the 14 ms aim, since its shadow map went from 4096 to 2048. Parts at 16.0 ms: 4096 map 2.8, tree distance 1.3 over 1.0 2.3, TAA over SMAA 1.9, beams 1.0, low over very low shadow filter 0.2.
* Redcedar, shore lean of spruce, standing trees and log clumps in clearcuts.
* Low and High looked at in pictures (only timed so far), popping check in movement, wind and cloud motion watched in movement, cloud shadows in clear and overcast weather, canopy at dusk and night.
* Roads, buildings and water do not take cloud shadows yet; water does not read the shared wind.

## Known problems
* Under the default overcast sky forest interiors have scattered light but no sun spots.
* `dev/bench.tscn` frames near 16 s of the flight spend about 20 ms on the CPU (one chunk or window arriving); not traced.
* Flower choice and heights are from general knowledge, not from `research/`, which has no plant list.

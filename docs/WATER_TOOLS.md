# Water tools

Goal: players reshape water as freely as land. Water is placed and worked out from the ground, never simulated as a fluid.

## How water behaves

* **Rivers** keep what the player drew. The surface is worked out once: it only falls, stays below its banks and matches the water at its ends. It runs downhill whichever way it was drawn.
* **Lakes** save a spot and a level. The shape follows the ground again after every edit, so digging drains them and damming fills them.
* **The bed is a terrain edit** (`EditSource::River`), so undo, trees, roads and ground paint follow without extra code.
* **Flow** is a formula (`get_water_flow`), shared by queries and shaders.

## Compared with Cities: Skylines 2

From memory, not checked against the current version.

| | Skylines 2 | Here |
|---|---|---|
| Water during play | Simulated; sources are set in the map editor, players only reshape land | Players draw rivers, fill lakes, later move the map's own |
| Result | Floods and settles over time, hard to predict | Shown before the click, settles at once, full undo |
| Dams | Power dams in rivers | Phase 3 |
| Given up here | | Flood waves, tides, water piling up by itself |

## Phases

| Phase | What | State |
|---|---|---|
| 1 | Draw and remove rivers, streams, creeks and canals: path, width, depth, cut and raised banks, joins sea, lakes and rivers, undo, save | done |
| 2a | **Dry low ground** (user note, below) | next |
| 2b | Reroute: drag points of a drawn river, change its width and depth. The map's own rivers: close a stretch, fill its bed, take it over as a drawn river | |
| 2c | Ponds in one click: dig a bowl and fill it. Canals: straight, level, steep or walled banks | |
| 3 | Dams: a wall across a valley that fills the lake behind it and leads the river over or through | |
| 3 | Map lakes: lower, raise, drain. Fill in: a brush that raises ground to just above the water | |
| 4 | Shore brush: beach, gravel bar, cliff, quay. Wetlands: a painted area with the ground near water level, pools and reeds | needs the vegetation agent |
| Later | Islands, waterfalls (foam where a river falls steeply), floods as an event, sewage carried by the flow | |

## Dry low ground (phase 2a)

User note: water is an underground barrier, and low ground fills with water that is connected to nothing.

Cause: the sea is one flat disc, shown wherever the ground is below sea level. `water_flow` and `lake_spot_problem` use the same rule, so a pit dug inland below that level always looks flooded and no lake can be made there.

Plan:
1. In `crates/sim`, search from edited ground below sea level (only edits can make it) and mark what the real sea does not reach. Repeat when the ground changes, as for lakes.
2. `water_flow` and `lake_spot_problem` use that mask.
3. Hand the mask to `water_open.gdshader` as one small texture with its bounds; the sea is discarded there. Underwater view checks it too.

A trench from the sea then floods the pit, and filling the trench dries it. Low ground already in the map needs a check as well.

## Cheap to fake

* Widening, meanders and riffles: width and noise along the course, in the mesh only.
* Wetlands: ground paint, shallow pools and plants, no real groundwater.
* Draining and filling: move the level over a few seconds; the end state is already known.
* Waterfalls: foam and spray where the surface falls steeply.
* A river running low behind a dam: scale width and speed downstream.

## Rules for rivers now

* 2-120 m wide, 0.4-12 m deep, up to 8 km at a time.
* Cuts up to 25 m, raised banks up to 3 m; beyond that the tool says where and why.
* Not through roads, unless they are fixed at least 2 m above the water. Roads drawn later do not know about water: the builder has to raise them.
* The surface does not change when the ground is edited afterwards; raised ground buries the river there.
* Neither the map's lakes nor its rivers change their currents when a new river joins them.
* Trees do not yet prefer the banks of drawn rivers (`river_influence` reads the map's only).

## Code

`crates/sim/src/rivers.rs` (plan, carve, save), `crates/bridge/src/api/rivers.rs` (`preview_river`, `create_river`, `remove_river`, `get_river_at`, `get_river`), `render/water.rs` (`player_rivers`), `godot/tools/river_tool.gd`, `godot/ui/river_options.gd`. Check: `cargo test -p sim --release -- rivers::` and `tools/dev.sh godot res://dev/tests/river_test.tscn`.

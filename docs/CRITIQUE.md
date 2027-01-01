# Visual critique

Visual audit of existing captures (no Godot run). Sources: captures/water_look/sheet.png, captures/tests (roads_*, elevation_*, editor_1920x1080), captures/fol_low, captures/fol_new/horizon_low.png. Targets: docs/VISUAL_TARGETS.md and city-builder games.

## Ranked findings (owner lane, model)

1. **Elevated road** (elevation_road.png): the raised section is a free-standing slab with sheer walls and blunt ends, with no piers, graded embankment or ramp blend, in a bare round clearing. City builders show bridges or sloped fill. Owner: game-builder, sonnet; terrain blend world-builder, opus.
2. **Forest light** (fol_low/forest_ground): the floor and trunks are evenly dim, with no sun patches, dappling or scattered green light under the canopy. Owner: world-builder, opus.
3. **Road context** (roads_street, roads_junction): wide pale sidewalks on a rural road, uniform new asphalt, no shoulder, ditch or wear (SR 112, Hoko-Ozette targets). Owner: game-builder, sonnet.
4. **Road tint** (roads_street): the near road is flat light blue. Check whether this is an intended highlight or a fault. Owner: game-builder, sonnet.
5. **Clearcuts and bare ground** (horizon_low): large smooth tan patches with soft rounded edges. Target is straight edges, stumps, slash, leftover clumps and stream buffers. Owner: world-builder, opus.
6. **Forest variety** (fol_low, horizon_low): mostly one conifer shape and green; little alder along the river, no redcedar. Owner: world-builder, opus; tree asset game-builder, sonnet.
7. **Surf and shore** (water sheet): foam is two smooth, even ribbons and the wet sand band is faint. Rock collar at the cliff foot is thin. Owner: world-builder, opus.
8. **Underwater** (water sheet): flat teal with uniform shafts and no visible bed. Owner: world-builder, opus.
9. **UI legibility** (editor_1920x1080): road-type labels and road-card details are tiny grey text; statistics and overlay controls from docs/UI_DESIGN.md are largely absent. Owner: game-builder, sonnet.

## Captures stale or missing

* Stale (older than the latest water, sky or foliage work): shell_full, terrain, water, foliage, foliage_0101, tests/camera_*, tests/lake_*, tests/flow_city.
* Missing: a visible bridge (elevation_map_bridge.png shows only forest), current lake and river close-ups, Point of Arches, overcast road views, town with buildings, dark night for the planned camera tool.

## Water and terrain (user notes)

6. **texture**: Close up views of the ground sometimes show visual clutter or sparsity in grqass, vegetation or scatterers. Tuning and visual comparisons are needed.
7. **water**: Alongside the lack of a water tool, water acts as an underground barrier, and lower elevations pool with water even if noit connected to any.

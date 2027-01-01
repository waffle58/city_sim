# Roads and tools: state and leftovers

## Done
- Delete, bulldoze, split and road type changes are undoable (`snapshot_roads` / `restore_roads`).
- `get_road_profile_usage(id)`.
- New map cities get highways (Trunk, State Highway/Route) as real roads: `crates/sim/src/highways.rs`, "State Highway" type, fixed heights from the map, old saves unchanged.
- Start area: a "Rural Road" spur onto a levelled patch: `highways/start.rs`, `bridge.get_start_area()` -> x, z, radius.
- Test: `godot/dev/tests/highway_test.tscn`. It also checks the raise brush on map ground.
- `cape_flattery.csmap` road names patched so all of SR 112 is named; `tools/mapbake/roads.py` no longer merges different names (next bake needs checking).

## Left
- Camera should frame the start area: asked UI agent (`godot/app/main.gd`).
- Map bridges: piers and parapets come from `get_map_road_chunks`, which no GDScript draws (world lane).
- Deleting a highway leaves its bed in the ground.
- Terrain clipping fixed on simulation terrain: Follow roads cut and fill the full profile width, Fixed roads (highways, decks) cut only, and sag stations are lowered (`roads/earthworks.rs`). `highways/map_tests.rs` checks the preset city. Distant terrain LOD poking through is not covered (world lane).
- Default roads reach the map edge (State Highway 112 leaves east; its west end at Neah Bay is the real terminus, so no fake highway was added).
- Road surface wear, shoulders' cut banks (CRITIQUE.md 2, 3).
- Free elevation: bridges; elevated roads as embankment with occasional supports; tunnels (holes need a world agent); no terrain clipping.
- Road tools: slope smoothing, roundabout creator, TM:PE-like lane and junction rules (data now). Give calls to the UI agent.
- Redo (UI asked): terrain has no redo.
- Harness reports "passed" despite SCRIPT ERROR lines; grep logs for them.
- Godot test windows are not minimised (minimising stops rendering).
- Lake calls are now built (also `get_lake_surface`, `get_water_flow`); see `crates/bridge/src/api/lakes.rs`. A failed `probe_lake` returns only `ok` and `reason`; lakes refill after `finish_terrain_stroke`.

## Handover (tools and roads lane, end of session)
Build (`tools/dev.sh build`) and `cargo test -p sim -p city_bridge` (43 + 164) passed at close. UI already frames the start area (`godot/app/main.gd`, not re-run in game by this lane).

### Lake tool contract (agreed with the water agent)
On `CityBridge`, source `crates/bridge/src/api/lakes.rs`:
- `probe_lake(x, z)` -> `{ok, reason, ground_y, max_y, area_m2, depth_m}`; on failure only `ok`, `reason` (player-facing sentence).
- `preview_lake(x, z, surface_y)` -> `{ok, reason, surface_y, area_m2, depth_m, outline: PackedVector3Array}`; cheap after a probe, for a level slider.
- `create_lake(x, z, surface_y)` -> id or -1; `remove_lake(id)` -> bool; undo = remove / create with the same values.
- `get_lake_at(x, z)` -> id or -1; `get_lake_surface(x, z)` -> NaN when dry.
- `get_water_flow(x, z)` -> `{}` on land, else `{kind, lake_id, direction, speed, rate, surface_y, depth}`.
- Open slopes hold no water: dig or dam first. Water agent owns `sim/src/lakes.rs` and the drawing; tools agent writes `godot/tools/lake_tool.gd`, UI agent the panel.

### How to pick up
- Lane: `godot/tools/`, `godot/dev/tests/` (tools, tool_cost, camera, highway), `crates/sim/`, `crates/bridge/src/api/`.
- Road graph edits in a tool: wrap in `edit_roads(label, callable)` (`godot/tools/tool.gd`) so they can be undone.
- Terrain edit heights (`apply_edit`) are in height units, not metres (divide by `HEIGHT_UNIT`).
- Default roads spawn in `Sim::new_world` only; test with a new Cape city.
- After any test, grep the log for `SCRIPT ERROR`.
- Never delete `crates/sim/examples/` (tracked tools live there).
- Also reference the original repository and backups, legacy road features (i.e. intersections, debug paths, clipping prevention) were reletivly mature and good to utiolize or remake

## Lake tool and start patch
- `godot/tools/lake_tool.gd` with `godot/ui/lake_options.gd` (water level slider) and a "Lakes" toolbar button. Covered by tool_cost_test.
- Trees on the start patch are filtered in `WorldRender.poll_trees` (`render/mod.rs`); not checked by picture.

## Elevation and bridges (done)
- `world/roads/road_structures.gd`: map bridge piers/parapets; under raised roads an earth bank with buttresses, or deck and piers above 6 m or over water.
- Road options "Elevation" -/+ (also PageUp/Down) in `road_tool.gd`. Raised roads are `ElevationMode::Fixed`; roads 4.5 m apart in height do not join; splits keep the slope. Bridge calls: `add_elevated_road`, `preview_elevated_crossings`, `get_road_node_height`, `get_elevated_spans`.
- `dev/tests/elevation_test` passed; cargo tests 44 + 165 passed.

### Left
- Check by eye from the side: in the test shot the 12 m section looks like a solid brown wall, not deck and piers (maybe the road mesh's terrain blend strip on Fixed roads). Map bridge not yet seen in a picture (hidden by trees).
- Ground check may reject ramps on cross slopes; no cutting into hills.
- Upgrading or moving elevated roads, and snapping mid-road heights, are untested.
- Legacy git history not reviewed.
- Last run failed to load `ui/game_ui.gd` ("info" undeclared, line 113): not this lane's edit (likely mid-edit elsewhere). Rerun elevation_test once it parses.

## Raised road look (CRITIQUE 1, 3, 4)
- The brown wall under the 12 m section was the road mesh's terrain blend strip dropping to the ground. `road_mesh/mod.rs` now drops blend faces spanning more than `MAX_BLEND_DROP` (1.5 m); deck, piers and earth bank show (elevation_test side view, passed).
- Blue road tint: not present in the current `roads_street` capture. Most likely the select tool's hover highlight (`select_tool.gd`, intended), not confirmed.
- Not done: rural preset. Highway start spur already uses shoulders without sidewalks; the player default is still the street profile. Add a "Rural Road" preset after the existing ids in `RoadProfile::default_profiles`, keeping all profile capability.
- Left: the 0-6 m bank is a flat thin-looking wedge with blunt ramp ends; ground under the test roads drew flat grey in the last run (terrain shader, not a road file).

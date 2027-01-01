# Roads and tools: state and leftovers

## Done
- Delete, bulldoze, split and road type changes are undoable (`snapshot_roads` / `restore_roads`).
- `get_road_profile_usage(id)`.
- New map cities get highways (Trunk, State Highway/Route) as real roads: `crates/sim/src/highways.rs`, "State Highway" type, fixed heights from the map, old saves unchanged.
- Start area: a "Rural Road" spur onto a levelled patch: `highways/start.rs`, `bridge.get_start_area()` -> x, z, radius.
- Test: `godot/dev/tests/highway_test.tscn`. It also checks the raise brush on map ground.
- `cape_flattery.csmap` road names patched so all of SR 112 is named; `tools/mapbake/roads.py` no longer merges different names (next bake needs checking).

## Left
- Trees are not cleared on the start patch: tree/scatter owner should clear within `start_area`.
- Camera should frame the start area: asked UI agent (`godot/app/main.gd`).
- Map bridges: piers and parapets come from `get_map_road_chunks`, which no GDScript draws (world lane).
- Deleting a highway leaves its bed in the ground.
- Road surface wear, shoulders' cut banks (CRITIQUE.md 2, 3).
- Lake tool: wait for the water agent's `probe_lake`, `preview_lake`, `create_lake`, `remove_lake`, `get_lake_at`; undo by remove/create.
- Free elevation: bridges; elevated roads as embankment with occasional supports; tunnels (holes need a world agent); no terrain clipping.
- Road tools: slope smoothing, roundabout creator, TM:PE-like lane and junction rules (data now). Give calls to the UI agent.
- Redo (UI asked): terrain has no redo.
- Harness reports "passed" despite SCRIPT ERROR lines; grep logs for them.
- Godot test windows are not minimised (minimising stops rendering).
- Lake calls are now built (also `get_lake_surface`, `get_water_flow`); see `crates/bridge/src/api/lakes.rs`. A failed `probe_lake` returns only `ok` and `reason`; lakes refill after `finish_terrain_stroke`.

## Handover (tools and roads lane, end of session)
Build (`tools/dev.sh build`) and `cargo test -p sim -p city_bridge` (43 + 164) passed at close. UI already frames the start area (`godot/app/main.gd`, not re-run in game by this lane).

### Lake tool contract (agreed with the water agent; tool not written)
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

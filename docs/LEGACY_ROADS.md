# Legacy road features: what is missing or weaker now

Source survey of branch `overhaul` (working tree, including uncommitted edits) against the original code on `sim_test/master`. Nothing was built or run. "L:" is a path on `sim_test/master`; read it with `git show sim_test/master:<path>`.

## Bottom line

- The Rust core carried over. No function names in legacy `sim/src/roads.rs`, `junction.rs` or `pathfinding.rs` are missing now (names compared, not bodies). Graph, auto-intersection, junction surfaces, trims and lane connections do not need porting.
- The losses are mostly in the Godot editor: drawing aids and overlays. Several bridge calls they used still exist and no current script calls them.
- Crosswalks and lane arrows were never visible in the original either: `append_crosswalk_markings` and `append_lane_arrow_marking` (L: `crates/bridge/src/lib.rs`) are `#[allow(dead_code)]` with no callers. Only `stop_line.svg`, `crosswalk.svg` and `lane_arrow.svg` masks existed as assets.
- Unmerged `sim_test` branches are mostly shadow (SunField), material and docs work. None was found to hold a road feature (judged from tip subjects and diff sizes, not read in full).

## Ranked list

Effort: S under half a day, M about 1-2 days, L several days.

| # | Feature | Now | Legacy source | Effort | Port or remake |
|---|---------|-----|---------------|--------|----------------|
| 1 | Tangent-aligned curve controls | Missing in tool; bridge calls unused | L: `godot/road_editor.gd` `_snap_ctrl`, `_quadratic_control` | S | Port |
| 2 | Extension (trajectory) guides and snap | Missing | same file, `_trajectory_rays`, `find_trajectory_candidate`, `find_trajectory_intersection_candidate` | M | Remake |
| 3 | Junction markings: stop lines, crosswalks, turn arrows | Missing (never placed in legacy) | L: `crates/bridge/src/lib.rs` (two dead builders); `PLANNED_FEATURES.md` | M (stop lines, crosswalks), L (turn arrows) | Remake |
| 4 | Rural preset and shoulder surface | Weaker | Not a legacy feature | S preset, M surface | New |
| 5 | Debug paths overlay | Weaker | L: `godot/debug_paths.gd`; commits 3ad9324, 7fdc0ab, 1b2b963 | S | Port behaviour |
| 6 | Cut preview while drawing | Missing | L: `godot/road_editor.gd` `_update_preview_road_ghost` (`_preview_cut`) | S-M | Remake |
| 7 | Circular arc mode | Missing; `add_road_segment_arc`, `sample_circular_arc` unused | L: `godot/road_editor.gd` `_handle_arc_click` | S-M | Port |
| 8 | Measurement extras: distance ticks, bearing, arc radius, block spacing | Weaker | same file, `_update_distance_guides`, `_update_measurement` | S | Remake |
| 9 | Snap toggles and parent-relative soft angle snap | Weaker | same file, `_handle_key`, `_resolve_snap_pos`, `_soft_parent_tangent_snap` | S | Remake as UI toggles |

### Notes

1. `bridge.snap_curve_endpoint` and `bridge.quadratic_control_aligned_to_roads` (`crates/bridge/src/api/roads.rs`) make a curve leave a connected road smoothly. `godot/tools/road_tool.gd` uses neither. Freeform mode covers continuing from the last heading only, not Curve or Cubic mode, and not the far end.
2. Legacy cast rays outward from road ends (reach 30-500 m, default 220 m) and marked where two of them meet, so new roads could line up with or close onto existing ones. Current angle snap works only from the start node. Check `ray_hit_road_from_node` before writing new maths.
3. Use the existing approach trims (`junction_trim_distance` in `crates/sim/src/junction.rs`) to place bars just outside each junction mouth. The legacy builders take a centre distance and width and could be lifted into `crates/bridge/src/road_mesh/markings.rs`. The legacy arrow uses one height for the whole shape and ignores the miter scale, so rework it for slopes. Turn arrows need lane turn rules, which do not exist yet. Crosswalks need a rule for which junctions get them.
4. A "Rural Road" profile exists only as made by the highway start spur (`crates/sim/src/highways/start.rs`). The player defaults do not include it. Road shoulders are flat strips in the concrete material (`crates/bridge/src/road_mesh/mod.rs`, around line 340), so a rural shoulder likely reads as pavement rather than gravel. Map roads have their own sloped shoulders (`crates/bridge/src/render/map_roads.rs`). Add the preset after the existing profile ids and keep all profile fields.
5. `godot/ui/dev_overlay.gd` `_show_paths` builds the lines once when toggled, so they go stale after a road edit. Legacy rebuilt on each roads revision and showed direction arrows while the road editor was active. Rebuild on `get_roads_revision()` change and consider showing one-way arrows while drawing.
6. Legacy drew vertical faces where the ground stood above the planned road, showing the cut before building. Current preview only turns red for raised roads (`road_tool.gd` `_measure`). Earthworks now cut and fill on build (`crates/sim/src/roads/earthworks.rs`), so the preview should match those rules (including fill), not the legacy offset.

## Clipping prevention

Current code is stronger than legacy: earthworks cut and fill, sag lowering, deck clipping checks in the road tool, and terrain blend limits. No port is recommended. The known gap, distant terrain LOD showing through roads (`docs/ROADS.md`), was not solved in legacy either as far as this survey found.

## Junction limits that legacy shared

These were planned in `PLANNED_FEATURES.md` but not shown to be finished there: curb returns and sidewalk ramps at crossings, elongated skew-X intersections (commit 8ea1e8e, a plan), and a roundabout tool. Treat them as new work.

## Suggested order

1, 5 and 4 (preset) are small and quick wins. Then 3 (stop lines and crosswalks) for the most visible gain, then 2.

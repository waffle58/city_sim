# A06 split plan

Line numbers are the working tree on `overhaul`, 2027-01-01 (wave 1 edits uncommitted). Re-grep the `fn` name if they
moved; a range includes its doc comments and attributes. Start only after savefix2 has left `save.rs` and wave 1 is
committed. Allowed edits besides moves and deletions: `mod`/`use` lines and `pub(super)` on private items now called
from a sibling. `lib.rs` re-export paths stay as they are (`pub use` from `roads.rs`, `terrain.rs`, `sim.rs`).

## roads.rs (3,306) into roads/
| module | ranges |
|---|---|
| stays in roads.rs | 1-15, types 547-591, 616-723 (`Roads`, Clone, Default), lookups and maps 1255-1394 |
| profile.rs | 70-545, MIN_LANE_WIDTH 724-726, profile CRUD to `can_traverse` 1117-1254 |
| curve.rs | 727-1038, `arclength_to_param` 1090-1116 |
| spatial.rs | 17-68, 1039-1089, candidates, `closest_segment`, picks, ray hits 2182-2400 |
| geometry.rs | follow-height cache 593-614, centerline, heights, lanes, sidewalks 1838-2181, tangents 2401-2485 |
| edit.rs | add 1395-1598, delete, move, drag, `rebake_one` 1599-1837 |
| split.rs | split, undo, cancel, prune, orphans 2486-2729 |
| crossings.rs | 2730-3213 (`find_crossings` to `segment_between_with_geometry`) |
| terrain_follow_tests.rs | body of 3224-end |

Existing dead_end, earthworks, grading and test modules stay. Road profiles: every profile item moves, none is deleted.

## terrain.rs (1,899) into terrain/
| module | ranges |
|---|---|
| stays in terrain.rs | 1-33, Terrain struct, Clone, constructors, accessors 115-276, 356-364 |
| tiles.rs | Tile 34-59, vertex and chunk access 277-355, 448-477, 508-543, 571-623 |
| edits.rs | edit types 60-101, `remove_batches`, `set_raw`, apply/revert, brushes 624-932 |
| persist.rs (not `save`) | TerrainSaveData 102-114, `save_data`, `from_save_data` 365-447 |
| window.rs | `paved_map_roads`, `fill_heights`, `add_edits`, `paint`, `reset_to_source` 933-1055 |
| query.rs | extents 478-507, raw/natural reads 544-570, contours, heights, slope, raycast 1056-1452 |
| tests.rs | body of 1453-end |

No dead code found in terrain.rs (a name scan of its `fn`s shows a caller for each non-test function).

## sim.rs (1,584) into sim/
| module | ranges |
|---|---|
| stays in sim.rs | constants 9-31, `Sim` 34-75, `new*`, `spawn_map_highways` 111-196 |
| population.rs | derive_* 82-110, spawn, kill, cull, households, rolls 197-257, 307-397, 476-570, 578-655 |
| tick.rs | `move_civs` 258-306, `tick` 398-475 |
| inspect.rs | `civ` to `population_stats` 656-791, view structs 1373-1415 |
| road_edit.rs | 792-1051, 1229-1250, 1278-1371 (includes `spawn_civ_at_node`) |
| routes.rs | `seg_direction` to `bezier_turn_cubic` 1052-1228, `interpolate_route_position` 1251-1277 |
| tests.rs | 1416-end, both test modules |

## Dead code to delete
1. Sites. `grep -rn "sites\.push\|Site {" crates/sim/src` finds no push; the only `Site {` builders are `save.rs:447`
   (load) and the unrelated type in `highways/start.rs`. `sim.rs:168` starts the list empty.
   Delete `Site` (76-81), `site_count`, `site` (571-577), the `!self.sites.is_empty()` branch (288-291, keep the other
   path exactly), fields `sites`, `next_site_id` (67-68, 168-169). Keep event number 20 reserved in a comment.
   `save.rs` (35, 292-302, 399, 440-451, 566-567): keep the on-disk layout, writing an empty shard and 0.
   If a loader test feeds non-empty sites, keep the fields and report instead.
2. `get_sites_buffer`, `get_site_count`, `spawn_civs` (`bridge/src/api/citizens.rs` 39-93).
   `grep -rnw "get_sites_buffer\|get_site_count\|spawn_civs" godot` is empty. Also fix the header comment on line 1.
3. `remove_trailing_orphan_nodes`: bridge `api/roads.rs` 761 and sim `roads.rs` 2688-2703.
   `grep -rnw remove_trailing_orphan_nodes crates godot` finds only the definition and that one bridge wrapper.

Keep: `spawn_civs_at_road` (`dev_overlay.gd:102`, `tools_test.gd:328`), `spawn_civ`, `spawn_n`, `add_food` (runner).
Keep, not A06 scrap: road and terrain `#[func]`s with no GDScript caller (`add_road_segment_arc`, `sample_circular_arc`,
`snap_curve_endpoint`, `quadratic_control_aligned_to_roads`, `ray_hit_road`, `move_road_node`,
`split_road_segment_at`, `get_intersection_nodes_buffer`, `get_terrain_contour_lines` and others). They are road-editing
surface; deleting them risks capability.

## game_ui.gd (415): leave whole
It is small, every builder writes fields on `self`, and tests read `ui._root`, `ui._panels`, `ui.pause_menu`. Splitting
it is a rewrite, not a move, and no unused function was found. Record this as a deliberate skip.

## Agent briefs (run in turn: one cargo target; no shared files)
**Agent 1, roads and terrain.** Own `crates/sim/src/roads.rs`, `roads/`, `terrain.rs`, `terrain/`, and in
`bridge/src/api/roads.rs` only the `remove_trailing_orphan_nodes` wrapper. Apply both tables and deletion 3. Do not touch
`sim.rs`, `save.rs`, GDScript or docs. Verify `tools/dev.sh test`, same test count before and after;
`git diff --color-moved` shows moves, deletions and the allowed edits only.

**Agent 2, sim, scrap and docs.** After agent 1. Own `sim.rs`, `sim/`, `save.rs`, `bridge/src/api/citizens.rs`,
`docs/ARCHITECTURE.md` (has uncommitted edits: add, do not revert). Apply the sim table and deletions 1-2, then list all
new roads/, terrain/ and sim/ modules in ARCHITECTURE. Same verification, plus one old city loads and saves.

## For A07
After the split, id scans are in `sim/population.rs`, `sim/inspect.rs` and `bridge/src/api/citizens.rs`; A07's
"own: sim.rs" must read `sim.rs` and `sim/`.

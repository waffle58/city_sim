# M3 brief: divided highways with grass medians

After M2 and A06; run after M4's preset work, never beside it (both edit `roads/profile.rs` and `road_tool`-side files).
Rule: road profiles lose nothing. With `median_width` 0, geometry and meshes are byte-identical. No save layout change.

## Found (by grep; confirm)
* `profile.rs` `cross_section_on` / `carriageway_width_on` ignore `median_width`: both sides start at the centreline,
  so the 30.9 m Divided Highway has 11.4 m unplaced. `junction.rs` ~390, `roads/geometry.rs` ~261 (lanes) and
  `roads/dead_end.rs` ~98 assume the same. `road_mesh/chunks.rs` already hashes the median.
* `bridge/src/api/roads.rs` `create_road_profile` writes `median_width: 0.0`; `road_type_editor.gd` keeps `_median`
  only for the width sum, has no field, and `_profile()` does not return it. A copy of a divided road loses its median.
* M3 median: 11.4 m = 9.0 m grass + 1.2 m paved inside shoulder each side, no barrier (`m2_highways.md`; our pick).

## Step 1: Rust geometry (opus)
Own: `roads/{profile cross-section, geometry, dead_end}.rs`, `junction.rs`, `junction/`, `bridge/src/road_mesh/`,
`bridge/src/render/map_roads.rs`.

Tests first, each failing:
1. Cross-section: side edges start at +-median/2; outer to outer equals `width`; median 0 unchanged; asymmetric lane
   counts keep the median on the centreline; one-way ignores it.
2. Lane centres and `lane_connections` clear the median; dead end U-turns span it.
3. Mesh: a straight divided segment has a "median" part 9.0 m wide, paved inside shoulders, no asphalt under the grass,
   left edge lines yellow, no centre line.
4. Junctions at 90 and 30 degrees with divided x divided, x Local, x Highway, and a straight 2-lane to divided node:
   meshes finite, no inverted polygons, no grass inside the junction.
5. Dead end: finite mesh, grass stops short of the turnaround.
6. Scenery highway chunks have the same median and markings as the city segment at +-19980.

Build:
* Put the median offset in the cross-section so every user inherits it; check each `lane_width()` user.
* New mesh part `median` (own arrays, UV across and along). Top at road level, flush, no curb.
* Junctions: grass ends at the junction trim line with a rounded nose; the box is plain asphalt, lanes cross it.
  Where divided meets undivided, taper the median to 0 over about 30 m.
* Dead end: asphalt turnaround across the full width. Exit nodes at the playable edge get no cap
  (needs connection records; if absent, report it, do not fake it).
* Scenery part also gets lane paint (open M2 item).

## Step 2: Godot and the rest (after step 1 is committed; opus)
Own: `godot/`, `bridge/src/api/roads.rs`, `profile.rs` presets, `highways.rs`, `roads/earthworks.rs`.

Tests first, each failing:
1. Rust: new city has exactly one "Divided Highway", appended last (after Rural Road), also after the highway build;
   ids 0-3 unchanged.
2. `tools_test`: create, copy and edit a road type keep `median_width` (0 stays 0); lane width is unchanged.
3. Rust: graded bed covers the full 30.9 m plus blend on flat and side slope; no ground above the road surface.
4. `highway_test`: median part present inside and beyond the edge.

Build:
* `road_renderer.gd` `PARTS` and `road_structures.gd` `_build_map`: `median` with a grass material matching the terrain
  grass albedo and noise, mown and plain. No rocks, logs or tall tufts. Fade cleanly at distance, no LOD pop.
* Bridge API and editor: a "Median" SpinBox (0-30 m) in `_profile`, create, update and preview; median only for two-way.
* Preset: same values as `highways.rs` `divided_profile`; the map build looks it up by name. Old saves keep their list.
* Terrain blend: city highway spans are fixed-height (cut only). Make the ground meet both edges using
  `terrain_blend_width`, no floating slab, no poke-through. Keep scatter off the median (road strip paint covers it).
* Bridges: full-width deck, median solid concrete (no grass on decks), piers and rails at the outer edges.

## Checks and pictures
* `tools/dev.sh test`; `highway_test`, `tools_test`, `elevation_test`, `tool_cost_test`, `persistence_test`.
* Off-screen only. Into `docs/planning/m3/`: junction contact sheet (test 4 set), dead end, 2-lane taper, slope,
  bridge, SR 112 edge crossing, editor with the Median field, near and far view of the grass.
* Report frame time before and after on the highway view.

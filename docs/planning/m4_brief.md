# M4 brief: road fixes, presets, clean joins, roads see water

game-builder, opus. Start after A06 lands. Paths below are the a06 layout; line numbers are pre-split, grep the `fn`.
Checked by reading code on 2027-01-01; nothing was run or reproduced.

## Findings
- **R3 confirmed.** `roads/earthworks.rs` `undercuts`: `return false` in the station loop (line 339) clears the whole
  other segment after one level station.
- **R4 confirmed.** `road_tool.gd` `_undo_build` deletes by `closest_road_segment` within 1 m, plan view only.
- **Ramp under raised road confirmed.** `road_refusal` (`sim/road_edit.rs`) calls `steps_at_crossing` only when
  `heights` is Some. A ground road joins a deck under 4.5 m up (`passes_over`); `roads/grading.rs` pins the node to the
  deck height; no grade check.
- **Ramp wedge confirmed (look only).** `road_structures.gd` `_earth` is flat (0.27, 0.28, 0.17); `_build_span` closes
  the bank bluntly and skips pieces with gap under `MIN_RISE`.
- R1 looks already fixed (`_end_height` takes the road height); leave it.

## Tests first (each must fail before its fix)
1. `roads/tests.rs`: a fixed road met level at one point and undercut elsewhere (one curve) is refused; a plain level
   meeting is still accepted.
2. `sim/tests.rs`: ground road crossing a deck 4 m up with too short a run is refused with a reason; with a long enough
   run it is accepted; deck 0.2 m up accepted; 5 m passes over.
3. `tools_test.gd`: build across or under a raised road, undo, segment and node counts and deck unchanged; redo works.
4. `sim` test: new city has exactly one "Rural Road", lane width 3.35 m, also when `highways::start::build` ran.
5. `junction.rs` tests: all 15 pairs of the 5 presets (self pairs included), at 90 and 30 degrees, plus a dead-straight
   continuation: join succeeds, meshes finite, no inverted or empty polygon.
6. `tools_test.gd`: ground road over a river is refused; raised clear of it is accepted; too low is refused.

## Fixes
- R3: first collect meeting points (`gap < STATION_SPACING`, height difference under `GRADE_SEPARATION_M`). Skip only
  stations within `half(new) + half(other) + shoulder` of one and still level; test all the others.
- R4: in `road_tool.gd` `_build`, `snapshot_roads()` before `_node_for`/`_split_crossed_roads`; register with
  `keep_road_undo` (`tool.gd`); on failure drop the token. After undo, cancel leftover pending nodes (`added`). Delete
  `_undo_build` and `_distance_to_path` if unused. Check redo through `tool_manager.gd` `_step`.
- Ramp: in `road_refusal`, for `heights == None`, for each crossing of a fixed road that is joined, refuse when
  `gap / min(new_d, total - new_d) > max_grade() + 0.002` ("Too steep to reach the raised road: ..."). Put the helper
  beside `steps_at_crossing` in `roads/crossings.rs`. If the end is itself on the deck (gap about 0 there), use the
  free run only. Check the preview shows it.
- Wedge: give the bank the terrain grass look (world shader or matching albedo and noise), and taper it to zero width
  at the ground end instead of the closing wall. Keep the wall where it meets a bridge.

## M4 work
**Presets** (`roads/profile.rs` `default_profiles`, `highways/start.rs`)
- Append Rural Road last, so ids 0-3 do not move: width 7.9 (2 x 3.35 lanes + 2 x 0.6 shoulders; today's 7.3 gives only
  10 ft lanes), no sidewalk or curb, speed 11.
- `start.rs` `rural` then looks the profile up by name, no second copy. Old saves keep their own profile list; do not
  rewrite it (`save.rs` is not yours).
- Gravel shoulders: no shoulder surface field was found; check the road mesh builder (`bridge/src/render`) and colour
  by profile there. Do not change the save layout.
- M3 also adds a preset ("Divided Highway"): run one after the other, not together.

**Clean joins** (`junction.rs`, `junction/`, road mesh render): fix what test 5 finds. Sidewalk meets no-sidewalk
(Rural with Avenue) is the likely fault: end curb and sidewalk cleanly. Edit, never remove profile fields.

**Roads see water** (`road_tool.gd` `_blocked_by_water`, used at both call sites)
- `camera.surface_height` covers sea and lakes only. Also treat `bridge.get_water_flow(x, z)` with a river or stream
  kind as water, using its `surface_y` for the "too low over the water" rule (as `road_structures.gd` does for wet).
- Sample the centre and both edges (ground roads check only the centre now). Streams too: bridge required.
- Test in Rust that `water_flow` is None on a river's dry bank, so roads beside rivers stay allowed.

**Readout** (`road_tool.gd`, readout near line 570): length, grade and reason exist; cost does not. Add a display-only
cost (per-metre rate by profile width, higher for raised spans); no money system here (that is B work).

## Order and checks
1. Tests, then R3 and ramp (Rust). 2. R4 and water (GDScript). 3. Presets, joins, readout. 4. Wedge.
- `tools/dev.sh test`; `tools_test`, `elevation_test`, `river_test`, `tool_cost_test`.
- Contact sheet of all preset pairs and one low ramp (off-screen run).
- Do not touch `save.rs`. Road profiles lose no capability.

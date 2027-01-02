# Road fixes R1 and R2

**Done**
* R1: `_end_height` in `godot/tools/road_tool.gd` uses the deck height of a snapped road at every elevation. Test: `elevation_test`.
* R2: `road_refusal` refuses two fixed-height roads that cross 0.3 to 4.5 m apart (`steps_at_crossing` in `crates/sim/src/roads.rs`). Test in `sim.rs`.
  A ground road crossing a raised one still joins: a probe on flat ground showed it ramps up to the join without a step.

**Next**
* Rerun `tools_test`. It passed with R1, but while `game_ui.gd` did not compile and before the library held R2.
* R3, not started: it needs a rule for how near a level meeting to skip stations; a loose one would refuse roads allowed today.
* R4, not started. `_split_crossed_roads` in the road tool has the same weakness: it picks the nearest road in plan, ignoring height.

# Road fixes, second pass (M4 brief, bugs only)

**Done**
* R3: `undercuts` (`roads/earthworks.rs`) tests every station. Near a level meeting it compares against the height the
  ground road ramps to (12 % from the join) instead of clearing the whole segment. Two tests in `roads/tests.rs`.
* Ramp under a raised road: `too_steep_to_join` (`roads/crossings.rs`), called by `road_refusal` for ground roads, so the
  preview shows it. It allows for the level junction, and lets a ramp run back along a ground road it extends. Tests in `sim.rs`.

# Road fixes, third pass (roadfix3)

**Done**
* Ramps over the limit: `limit_grade` (`roads/grading.rs`) averaged an upper and a lower surface, but a fixed node cannot
  move to that average. Ground samples too low near a deck pulled it 5 cm below the deck, a step in the first 2 m (14.7 %).
  Free heights are now first brought within reach of the fixed ones. `accepted_ramps_reach_the_raised_road_without_a_step`
  is no longer ignored.
* R4: `_build` in `godot/tools/road_tool.gd` takes a road snapshot and undo restores it, then drops the start point. The tool
  no longer splits crossed roads; the Rust builder does, and respects height. Test: `_stacked_roads` in `tools_test.gd`.

**Next**
* Ramp wedge in `godot/world/roads/road_structures.gd`, not started: flat `_earth` colour, and the closing wall at the ground
  end (`_build_span`, "Closes the bank"). Taper it where the deck end is near the ground; keep the wall where a bank meets a
  bridge. Pieces with under `MIN_RISE` are skipped, so the bank also starts abruptly. Use the terrain's grass look.
  Check with one picture: `elevation_test` writes `elevation_side`.
* Not rerun after R4: `elevation_test` and `highway_test`.

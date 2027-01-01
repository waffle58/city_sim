# Road fixes R1 and R2

**Done**
* R1: `_end_height` in `godot/tools/road_tool.gd` uses the deck height of a snapped road at every elevation. Test: `elevation_test`.
* R2: `road_refusal` refuses two fixed-height roads that cross 0.3 to 4.5 m apart (`steps_at_crossing` in `crates/sim/src/roads.rs`). Test in `sim.rs`.
  A ground road crossing a raised one still joins: a probe on flat ground showed it ramps up to the join without a step.

**Next**
* Rerun `tools_test`. It passed with R1, but while `game_ui.gd` did not compile and before the library held R2.
* R3, not started: it needs a rule for how near a level meeting to skip stations; a loose one would refuse roads allowed today.
* R4, not started. `_split_crossed_roads` in the road tool has the same weakness: it picks the nearest road in plan, ignoring height.

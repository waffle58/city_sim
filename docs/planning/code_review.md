# Code review, master..overhaul (A04, 2027-01-01)

Read-only, by risk, not the whole diff. Nothing was built or run. "Confirmed" means the path was followed in the code, not reproduced.

## Save and recovery (owner: save)

S1. **Medium, confirmed. No flush to disk before the old save is deleted.** `crates/sim/src/save.rs` `write_json` uses `fs::write`, and `Sim::save` removes `.bak` straight after the last rename.
No file is synced. After a power cut or a hard crash (this machine has had driver timeouts) the renamed folder can hold empty or zeroed files, with the good copy already gone.
Fix: `sync_all` each file (the map only when newly written), and keep `.bak` until the next save has finished.

S2. **Medium, confirmed. A city deleted after a recovery comes back.** `godot/app/menu.gd:289-301` and `:339` (`delete_save`).
`recover_saves` restores from `.tmp` and leaves `.bak`; `delete_save` trashes only the city folder, then calls `show_load`, whose `list_saves` runs `recover_saves` and renames the old `.bak` into place. The same happens when `save()` could not delete `.bak` (its error is ignored).
Fix: trash `<city>.bak` and `<city>.tmp` with the city. Needed before S1's "keep `.bak`".

S3. **Low, confirmed path, rare. Two failed swaps in a row can hide the city.** `crates/sim/src/save.rs` end of `Sim::save`.
If the rename of `.tmp` fails and putting `.bak` back fails too, the next save deletes `.bak` although no city folder exists. If its rename fails as well, only `.tmp` is left, which `recover_saves` ignores by design.
Fix: delete `.bak` only when `final_path` exists.

S4. **Low, confirmed. The clock is saved outside the safe swap.** `godot/app/main.gd:272-280`.
`clock.json` is written after the folder swap, so a crash in between, or a recovery from `.tmp`, opens the city at day 1. If only the clock fails, the player is told the whole save failed.
Fix: pass day and hour to `save_world` and write them with the rest.

S5. **Low, confirmed. A non-finite number makes a save that cannot be read.** `crates/sim/src/save.rs` `write_json`: serde_json writes NaN and infinity as `null`, which an `f32` field refuses on load. Saving reports success and replaces the good copy.
Raised road heights, rivers and trees are checked on entry. Fix: refuse to save (keep the old copy) when a road node, curve or height is not finite.

## Roads (owner: roads)

Earthworks findings 1 and 2 in `docs/BUGS_2027-01-01.md` are now handled for player roads: `Sim::road_refusal` (`crates/sim/src/sim.rs`) refuses undercuts, steep grades and non-finite heights. Finding 4 is eased: banks reach 96 m (64 m deep).

R1. **High, confirmed in code. Ending or starting on a raised road at elevation 0 joins it at ground level.** `godot/tools/road_tool.gd:528` (`_end_height`) with `:302` (`_node_for`).
For a snap of kind "road" at elevation 0 the end height is the ground, but `_node_for` still splits the deck and shares its node. A new road then follows the ground while the deck passes metres above the same node: a junction with a vertical step that routing treats as connected. Snapping to an existing node is right, because it takes the deck height.
Fix: use `_road_height(snap)` when that road is fixed, or do not snap to a road `GRADE_SEPARATION_M` or more above the ground at elevation 0.

R2. **High, confirmed in code. A raised road 2 or 4 m above another joins it with a step.** `crates/sim/src/roads.rs` `passes_over` and `add_segment_auto_in_place`.
Crossings closer than 4.5 m are joined, but each road keeps its own height at the new node (`piece` interpolates the new slope only). The tool raises in 2 m steps (`road_tool.gd:17`), so this is easy to do. `road_refusal` does not check it.
Fix: refuse a crossing with a height difference between about 0.3 m and 4.5 m ("raise the road to pass over, or lower it to join"), in `road_refusal` so that the preview shows it.

R3. **Low, confirmed. `undercuts` forgives a whole road after one level meeting.** `crates/sim/src/roads/earthworks.rs`, `undercuts`, the `return false` inside the station loop.
A road met level at one point and undercut elsewhere (curves, two crossings of one long segment) is accepted. Fix: skip only the stations near the meeting.

R4. **Low, suspected. Undo of a build works by position, not by snapshot.** `godot/tools/road_tool.gd:270` (`_undo_build`).
It deletes segments nearest to the path within 1 m in plan; where another road crosses above or below, that one can be nearest, and heights are ignored. Other road tools use `snapshot_roads`/`restore_roads`; use them here too.

## Open bugs checked

**Ramp wedge (owner: roads): cause confirmed in code, picture not reproduced.** It is the earth bank itself, not stray road or terrain geometry. `godot/world/roads/road_structures.gd:33` gives it a flat dark olive colour (0.27, 0.28, 0.17) without texture; `_build_span` draws it under every stretch up to 6 m high, with a blunt closing wall at the first and last piece. Where a piece has under 0.2 m gap it is skipped, so the bank starts abruptly.
Fix: draw the bank with the terrain's grass material, or shape the terrain under low ramps, and taper the bank to nothing at the ground end.

**GPU driver timeout (owner: terrain): known trigger closed, GPU link unproven.** The guards exist: `camera_rig.gd:82`, `:94`, `:169` and `queryable_spot` in `crates/bridge/src/api/terrain.rs:217`.
Nothing in the code proves that non-finite data caused the GPU hang. Remaining gap, low: `queryable_spot` is used only in `api/terrain.rs`; the road, lake, river, tree and citizen calls do not use it (trees, rivers and elevated roads have their own finite checks in the sim). `add_road_node` should reject non-finite positions, which also covers S5.

## Unwrap list in BACKLOG.md

The line numbers there are out of date. All non-test cases in the reviewed crates were listed; none found that a player can trigger.

| Now at | Verdict |
|---|---|
| `crates/sim/src/roads.rs:1255`, `:1544` (ID space) | Needs 4 billion ids. Safe. |
| `crates/sim/src/roads.rs:2032`-`2154` (validated profile) | Safe: a profile in use cannot be deleted, undo brings back needed ones, load checks references. |
| `crates/sim/src/sim.rs:1169`, `:1171` | Safe: positions are only non-empty after a segment was stored. |
| `crates/sim/src/sim.rs:1259`, `crates/bridge/src/api/citizens.rs:145` | Safe: empty routes return earlier. |
| `crates/bridge/src/lib.rs:57` (thread start), `:91` | Only if the system cannot start a thread. Acceptable. |

The backlog entry can be closed.

## Order of work

1. R1, R2 (roads). 2. S2, then S1 and S3 together (save; S2 first). 3. Ramp wedge (roads). 4. S5 with the `add_road_node` check. 5. S4, R3, R4.

## Not reviewed

Highway start layout, junction mesh, road markings, most of the bridge's render code, map import, lakes, rivers and water. Terrain and forest save and load were read; no fault found.

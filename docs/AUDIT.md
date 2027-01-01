# Gap audit, 2027-01-01 (static: nothing built or run)

## Exists now
Map bake, terrain clipmap, first-pass water, sky and day/night, forest and meadow (in flux), menu (new, load, delete, heightmap),
pause menu with save, road type editor, road/select/bulldoze/terrain tools with undo, contour and slope overlays, clock and speed,
population stat, versioned save (v24: terrain edits, lakes, highways, start area). In progress, uncommitted: highway spawn, player lakes (sim only).

## Due when active and queued work ends
Default highways and start patch; lake tool; water flow; wind; bridges, elevated roads, tunnels; road tools; redo; remaining UI registries and
road editor items; editable scatter; road rendering and CRITIQUE 1-3; terrain/road edits updating the world; 12-view pass; one code review.
Roadmap "Next" (connected roads, intersections, zoning, buildings, traffic, economy) comes after.

## Gaps on no list
"Now" = no collision with vegetation/terrain, water or roads/tools/crates work.

| P | Gap | Owner | Files | Start |
|---|---|---|---|---|
| 1 | Quitting can lose work: no autosave, no unsaved-changes prompt on window close | sonnet | godot/app/main.gd, ui/pause_menu.gd | now |
| 1 | Clock and day are not saved (`clock_hours`, `day` live only in main.gd) | sonnet | godot/app/main.gd, session.gd; or crates/sim/src/save.rs | now if Godot-side |
| 1 | New city camera goes to road node 0, not `get_start_area()` (highway_test only reads the getter) | sonnet (roads agent) | godot/app/main.gd:127 | with start-area task |
| 1 | No single command runs cargo tests and all godot/dev/tests; no CI; menu_test flaky | sonnet | tools/dev.sh, godot/dev/tests | now |
| 1 | No save/load round-trip test through the app covering terrain edit, road, lake, highways, then undo | sonnet | godot/dev/tests (new) | after roads and lakes |
| 2 | No export preset; .gdextension loads from `res://../target/release`, so an export cannot find the library | sonnet | city_sim.gdextension, godot/export_presets.cfg, tools/dev.sh | now (try the export when builds are free) |
| 2 | README.txt is near empty: no build, run or test steps | haiku | README.txt | now |
| 2 | Repo weight: godot/assets is 411 MB, no LFS; check large .res churn before pushing more history | haiku | .gitignore, godot/assets | now (report only) |
| 2 | Debug scripts left in the map tool (d1-d3, t1-t4, tx, v1-v8) and an `eprintln!` in start.rs | haiku / roads agent | tools/mapbake; crates/sim/src/highways/start.rs:186 | mapbake now |
| 3 | No audio of any kind (wind, water, UI); on no roadmap | sonnet | new godot/app module | now, after owner says yes |
| 3 | Non-test unwraps and other BACKLOG debt have no scheduled pass | sonnet | crates/sim | after roads |

## COVERAGE.md corrections (haiku or delegator, now)
- Row 47: `tools/mapbake/validate.py` already exists; the open work is running it. Roadmap milestone 1 needs it to pass.
- Rows 24, 46 (road rendering, CRITIQUE 1-3 "queued") duplicate active row 33.
- Rows 43-45 disagree on who has foliage (opus, or sonnet game-builder).
- Row 35 "create, remove, save": saved in terrain data, but crates/bridge/src/api has no lake call and there is no UI yet. Not usable by a player.
- UI_DESIGN lists `add_settings_page` and per-feature `*_module.gd`; code has three registries and one modules.gd (row 25 covers only the former).
- Roadmap milestone 1 "each tool has a passing scripted test" and 1b mouse-only: tests exist, not re-run here.
- HANDOVER.md "Paused" and "Next" sections are stale; PROGRESS.md is a dead snapshot.

## Suggested next worker
One sonnet game-builder: autosave and quit prompt, persist clock, test runner, export preset (all outside active files).

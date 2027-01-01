# Handover: persistence, test runner, export (AUDIT rows: autosave/prompt, clock, test command, export preset)

Role: game-builder (sonnet).

## Done
* Close-window prompt: "Save and quit / Quit without saving / Cancel" when there are unsaved changes (`app/main.gd` `_notification`, `has_unsaved_changes`; `ui/pause_menu.gd` `ask_quit`).
* Unsaved = roads, terrain, road-profile or player-lake revision differs from last save, or 60 s of unpaused play.
* Autosave every 5 minutes (`AUTOSAVE_SECONDS`), in place over the city, skipped while a mouse button is held and when `Quality.persistent` is false (tests, so autosave itself is untested). "Exit without saving" therefore reverts to the last save or autosave.
* Clock and day saved to `<save>/clock.json`, loaded on open. Godot-side only.
* `tools/dev.sh test`: cargo tests, bridge build, every scene in `godot/dev/tests`; log in `target/test.log`.
* `tools/dev.sh export` and `godot/export_presets.cfg` ("Windows Desktop", output `target/export`). `app/session.gd` resolves `res://../` beside the exe in exported builds.
* New test `godot/dev/tests/persistence_test.tscn`: passed (5/5).

## Not done
* Export never succeeded: no export templates at `%APPDATA%/Godot/export_templates/4.7.2.stable`. Only the preset was accepted as far as the template check. Unverified: that the exported game finds `city_bridge.dll` (expected: Godot copies it beside the exe and falls back to that folder, so the `.gdextension` is unchanged).
* No full `tools/dev.sh test` run completed. The one run was stopped for end of session.
* In that partial run, `layout_test` reported 7 FAILED (at 3840x2160: "save as new adds a type", "slope and contours show together", "overlays switch off", and others) with a script error trace through `tools/road_tool.gd:195 _build`. Not investigated; other agents were editing at the time. The pause menu change could in principle be involved, so check it.
* Autosave has no settings toggle.

## Next step
Run `tools/dev.sh test` on a quiet tree, triage `layout_test`, then install export templates and run `tools/dev.sh export`.

## Files
`godot/app/main.gd`, `godot/app/session.gd`, `godot/ui/pause_menu.gd`, `tools/dev.sh`, `godot/export_presets.cfg`, `godot/dev/tests/persistence_test.{gd,tscn}`.

## Run
`tools/dev.sh test`; one scene: `tools/dev.sh godot res://dev/tests/persistence_test.tscn`.

## Pitfalls
* A scene can print "passed" despite `SCRIPT ERROR` (the error aborts `run()`). `dev.sh test` counts any such line as a failure; a single-scene run does not, so grep for it.
* A stale `city_bridge.dll` floods `SCRIPT ERROR: Nonexistent function ...` and makes runs very slow. Run `tools/dev.sh build` first.
* The full run takes many minutes and takes the dev lock per scene. Run it in the background.
* Replace `tools/dev.sh` atomically (write `.new`, then `mv`).

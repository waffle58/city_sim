# Handover: persistence, exit, test runner, export (AUDIT rows: autosave/prompt, clock, test command, export preset)

Role: game-builder (sonnet).

## Done
* Exit wording (beta): the pause menu has "Save and exit to menu" and "Exit to menu". "Exit to menu" asks first when there are unsaved changes: "Save and exit" / "Exit and lose those changes" / "Cancel". Closing the window asks "Save and quit" / "Quit and lose those changes" / "Cancel" (`ui/pause_menu.gd` `_leave`, `_ask`, `ask_quit`).
* Unsaved = roads, terrain, road-profile or player-lake revision differs from last save, or 60 s of unpaused play (`app/main.gd` `has_unsaved_changes`).
* Autosave every 5 minutes (`AUTOSAVE_SECONDS`), in place over the city, skipped while a mouse button is held and when `Quality.persistent` is false (tests, so autosave itself is untested). "Exit without saving" therefore reverts to the last save or autosave.
* Interrupted-save recovery (a `.tmp` file is used if the save was cut short); load errors are shown. Both are untested in play.
* Clock and day saved to `<save>/clock.json`, loaded on open. Godot-side only.
* `tools/dev.sh test`: cargo tests, bridge build, every scene in `godot/dev/tests`; log in `target/test.log`. It passes in full in the beta.
* Release export: `tools/dev.sh export` writes `target/export/CitySim.exe` (preset "Windows Desktop" in `godot/export_presets.cfg`). Ship the whole folder (about 790 MB). Export templates are in `target/export_templates`; deleting `target/` means fetching them again. The exe saves to `saves/` beside itself (`app/session.gd` resolves `res://../` in exported builds).
* Test `godot/dev/tests/persistence_test.tscn` passes (5/5).

## Not done
* Autosave has no settings toggle.
* Saving runs on the main thread (a long save can pause the game).
* Untested in play: load-error screen, refusal messages, the .tmp recovery.

## Next step
Keep `tools/dev.sh test` passing after each change. Beta checks that involve exit and recovery are listed in [COVERAGE.md](../COVERAGE.md).

## Files
`godot/app/main.gd`, `godot/app/session.gd`, `godot/ui/pause_menu.gd`, `tools/dev.sh`, `godot/export_presets.cfg`, `godot/dev/tests/persistence_test.{gd,tscn}`.

## Run
`tools/dev.sh test`; one scene: `tools/dev.sh godot res://dev/tests/persistence_test.tscn`.

## Pitfalls
* A scene can print "passed" despite `SCRIPT ERROR` (the error aborts `run()`). `dev.sh test` counts any such line as a failure; a single-scene run does not, so grep for it.
* A stale `city_bridge.dll` floods `SCRIPT ERROR: Nonexistent function ...` and makes runs very slow. Run `tools/dev.sh build` first.
* The full run takes many minutes and takes the dev lock per scene. Run it in the background.
* Replace `tools/dev.sh` atomically (write `.new`, then `mv`).

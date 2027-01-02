# Review of the uncommitted wave 2 work

By reading only; nothing was run. "Confirmed" means the code path was followed end to end.
No way was found for rename, save as or Continue to overwrite or delete a city.

## Saves and menus

1. **Confirmed path, rare, medium. A finished first save can become invisible and block its name.** `crates/sim/src/save.rs:386`:
   if the last rename (`.tmp` to the city) fails, as when a scanner holds a file, a new city leaves only `Town.tmp/complete`.
   `recover_saves()` (`godot/app/menu.gd`) starts only from `.bak` folders, so Load never shows it, while `name_taken()`
   (`godot/app/saves.gd:23`) and `save_new()` (`save.rs:396`) refuse "Town" from then on. It cannot be deleted in the game either.
   Applies to New city and Save as. Fix: in `recover_saves()` also move a complete `X.tmp` into place when neither `X` nor `X.bak` exists.
2. **Confirmed, low. Rename leaves `.tmp` and `.bak.tmp` behind.** `godot/app/saves.gd:50` moves only the city and `.bak`. A
   complete `Old.tmp` (a later save that failed) or an undeletable `Old.bak.tmp` keeps "Old" refused for good; with fix 1 alone,
   `Old.tmp` would come back as a second city. Fix together with 1: rename those two as well.
3. **Confirmed, low. A failed undo of a rename is reported as "could not be renamed".** `saves.gd:51` ignores the result of moving
   the city back. The city is then under the new name, and the old `.bak` is recovered as an older second city. Nothing is lost.
   Fix: move `.bak` first and the city last, or check the second result and say so.
4. **Confirmed, low. Save as reports failure after it has switched.** `godot/app/main.gd:290`: if only the clock file fails, the game
   already runs on the new name, the panel stays open, and a retry says the city exists. Fix: close the panel and show a notice.
5. **Suspected, low. Windows device names pass.** `saves.gd:8` accepts "con", "nul", "com1" unless Godot's `is_valid_filename()`
   refuses them. The save may fail at the last rename, which then gives 1. Fix: refuse them, also with an extension ("nul.x").

## Sea

6. **Confirmed path, low. A failed mask is never tried again.** `crates/sim/src/sea.rs`, `SeaWatch::poll`: `asked` is set before the
   thread starts, so after a failed start or a panic nothing happens until the ground changes. In a new city all low ground then
   stays sea. Fix: clear `asked` when `spawn` fails; on `Disconnected`, retry once and log it.
7. **Suspected, low. Inland sea or lake is decided at one cell.** `sea.rs:250` asks `lake_at` only for the first low cell found. If
   a river bed below sea level joins a deep lake of over 1 km2, that cell may lie in the river and the lake bed becomes sea.
   Fix: test a cell of each tile of the body, or count the lake's share.

## Read and found sound

- `ids.rs`: public codes cannot collide within a world; row maps follow deaths, culled dead and households, and are rebuilt on load.
- `grading.rs`: `limit_grade` holds fixed heights when they can be met, also where no fixed height is connected. (Nit: `undercuts` in `earthworks.rs` rounds run length up by under one station.)
- Road undo: splits come back whole, failed builds drop their snapshot, ids are not reused, road types made since are kept, and the
  65 snapshots cover the 64 undo steps. `Save as` drops unfinished steps first and keeps the undo list.
- `sea.rs`: flooding across tile edges, cut-off water, and dug pits that reach the sea. Player lakes lost before the first mask return.

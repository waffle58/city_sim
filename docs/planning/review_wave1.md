# Review of the uncommitted wave 1 work

By reading only; nothing was run. "Confirmed" means the code path was followed end to end.

## Ways to lose a city

1. **Confirmed, medium. An interrupted save can be overwritten by a new city.** `godot/app/menu.gd:305`
   `recover_saves()` runs only from `list_saves()`, so only on the Load page. After a crash between the two renames
   in `save.rs:365-372` only `X.bak` and `X.tmp` exist. If the player goes straight to New city, `_free_name()` (390)
   and `create_city()` (360) see "X" as free. Creating it wipes `X.tmp` (`save.rs:276`), and the second save wipes
   `X.bak` (`save.rs:367`). Fix: call `recover_saves()` when the menu opens and at the start of `create_city()`;
   treat a name as taken while its `.bak` exists.
2. **Confirmed, low. A city called "Town.BAK" is the backup folder of "Town".** `godot/app/menu.gd:386` and 312 test the
   suffix with case, Windows folders ignore it. Saving "Town" twice deletes the other city (`save.rs:367`), and
   deleting "Town" trashes it. Fix: use `city.to_lower()` in `_usable_name`, and the same in the two listing functions.
3. **Confirmed path, rare. Recovery can prefer a cut-off `.tmp` to a good `.bak`.** `godot/app/menu.gd:296-301` only
   checks that `households/data.json` exists, but `save.rs:122` creates it before writing. Needs a missing city folder
   plus a disk-full or crash in that last file. The `.bak` survives, but is then never offered, and Delete trashes it.
   Fix: write an empty `complete` marker last in `save()` and require it for `.tmp`.

## Saving

4. **Suspected, medium. A locked file in `X.bak` blocks every save.** `save.rs:367` ignores a failed
   `remove_dir_all`; the rename on 368 then fails because `.bak` still exists. The city on disk stays, but play since
   then cannot be saved. The `.bak` now lives on between saves, so a virus scanner, sync tool or open window has far
   longer to hold it. Fix: if removal fails, rename the old `.bak` to a spare name, or retry, and report the reason.
5. **Confirmed, low. No way back to the kept backup.** If a city fails to load (`godot/app/main.gd:65`), the player only
   gets the error, though `X.bak` may be sound. Fix: offer "Open the previous save" there.

## Roads

6. **Suspected, low. A ground road can still join under a raised one with a steep ramp.** `sim.rs:927` checks
   `steps_at_crossing` only when `heights` is given. A road that follows the ground and crosses a fixed road less than
   4.5 m up joins it (`roads.rs` `passes_over`), and no grade check covers that ramp. Fix: test a 4 m case; refuse if
   the ramp exceeds `max_grade`.

## Views and weather

7. **Suspected, low. Wind set by hand outlives a change of the weather setting.** `weather_state.gd` `follow()` keeps
   `_wind_set`, while cloud cover set by hand is dropped. Fix: clear `_wind_set` in `follow()`, or say so in the panel.
8. **Confirmed, cosmetic. Wood light goes stale for unloaded chunks.** `vegetation_renderer.gd` `_drop()` leaves the
   chunk in the wood map, so trees felled while it is unloaded still shade until it loads again.

## Read, no bug found

The delete order in `delete_save` (leftovers first, city last, stops at the first error), `sync_all` in `save.rs` and
`mapdata.rs`, `road_tool.gd:528`, `arrows.rs`, `trees.rs` `wood()`, `weather_panel.gd`, `wind_map.gd`, `sky.gd`,
`scatter.gd`. Shaders and `tools/mapbake` were only skimmed; `grassland.py`, the scripts in `godot/dev` and the
`.csmap` were not reviewed.

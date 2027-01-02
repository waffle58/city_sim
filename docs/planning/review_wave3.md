# Review of the uncommitted wave 3 work

By reading only; nothing was run. "Confirmed" means the code path was followed end to end.
Ranked. No way was found for save as, rename or Continue to overwrite or delete a city.

1. **Confirmed, medium. Cities saved before this change lose roads.** `crates/bridge/src/render/map_roads.rs:209` hides every road that is
   now a highway inside the city, but `crates/sim/src/save.rs:561` only restores the old flag and adds no roads. Bayview Avenue, Fort Street,
   3rd Avenue, Makah Passage, Sekiu River Road and Hoko Ozette Road are then neither scenery nor city roads. SR 112 stops at its last old
   point, short of the edge, with a gap and a dead end and no exit; its eastern part is two lanes on a 30.9 m bed (`designate.rs:55`).
   `SAVE_VERSION` is still 26 (`save.rs:17`), so nothing says so. Fix: raise the version and refuse or warn for older
   map cities, or save which map roads the city owns and hide only those.
2. **Confirmed gap, medium. A bulldozed exit is hard to connect again.** `crates/sim/src/highways/exits.rs:10` wants a node within 1 m of the exit,
   and no game script uses the exits (only `highway_test.gd` does), so the road tool neither shows nor snaps to them. A road ended
   2 m off stays a dead end. Fix: give `road_tool.gd` the exits as snap points.
3. **Suspected, low. A map point close to the edge can lose the exit.** `highways.rs:193` shares one node per rounded metre. If the crossing added by
   `with_crossings` rounds to the same metre as the point before it and the curve fit splits there, both ends are one node, the piece is
   refused and the error dropped (`highways.rs:208`). The node can be up to 1.4 m from the exit, past the 1 m reach. The shipped map has
   a test for its two exits (`map_tests.rs`); other edges or city sizes do not. Fix: in `with_crossings` drop points within 2 m of a cut.
4. **Suspected, low. One road can be listed as two exits.** `exits.rs:39` adds an exit per map record, while `spawn` expects two records over the same
   ground. Both would report the same node and count its lanes twice once traffic uses them. Fix: skip an exit within 1 m of one in the list.
5. **Confirmed, low, open from wave 2 (6). A failed sea mask is not tried again.** `crates/sim/src/sea.rs:658` sets `asked` before the thread starts; a failed
   start (663) or a panic (652) leaves all low ground as sea until the ground changes. Fix: clear `asked` on a failed start; retry a panic once.
6. **Suspected, low, open from wave 2 (7). Inland sea or lake is decided at one cell.** `sea.rs:250` asks `lake_at` for the first low cell only; a river
   bed joined to a deep lake over 1 km2 can turn the lake bed into sea. Fix: test one cell in each tile of the body.
7. **Confirmed, rare, low. A rename can be refused for the wrong reason.** `godot/app/saves.gd:26` rightly treats an unfinished `New.tmp` as free, but when the
   old city has a complete `.tmp`, line 63 cannot move it onto that folder and blames another program. Everything is moved back. Fix: give
   that case its own message, or trash the unfinished `New.tmp` first.

## Read and found sound

- Wave 2 points 1 to 5 are fixed: lone finished `.tmp`, leftovers in a rename, its undo, the clock notice, device names.
- `sea.rs`: flooding in and across tiles, dug and refilled ground, masks that arrive after another city was loaded, redraw areas.
- Mask use: the sea shader discards dry ground and leaves lakes alone; camera and underwater view ask the same mask.
- `designate.rs`: applying it again to a map saved with a city gives the same roads and widths. City and scenery use one edge test.

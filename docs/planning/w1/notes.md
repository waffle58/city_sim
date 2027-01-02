# W1 water prototype: notes

State: **recorded runs done; launcher works, but "Lake up 2 m" starts without its trees** (see Next 1). Dam and Trench can be judged.
Pictures: `contact_sheet.jpg`. Rows: dam wide, dam close, lake up 2 m wide, close, trench wide, close; time runs left to right,
last column settled. Posed stills at parts of 10 s, not frames of a timed run. `survey_sheet.jpg` is the older, superseded one.

## Done
* `godot/dev/proto_water/`: `proto.tscn`, `proto.gd` (sites, wall, trench, timing, recording, buttons), `proto_shaders.gd`
  (the game's water and tree shaders, patched at run time by text replacement; an error is printed if the originals change).
* Method: the game's lake search finds the end state; the final sheet is drawn at once and only its height moves. A small
  "reach" texture hides hollows the water has not got to.
* Trench moved: shore (-2756, -9164), pit (-2480, -9440). No map road within about 180 m of the pit.
* Flat-flood camera raised, silt colour toned down, surf in the full pit cut to a tenth.
* Trees in the basin stand until the water reaches them, then topple and go under. The vegetation is kept from hearing of
  the new lake (`_hold_trees`), and the tree shaders read level and reach. Works in the recorded runs.

## Measured (RX 580, 1920 x 1080, medium, vsync off, ms; one run each)
| Scene | Still before | 3 s | 10 s | 30 s | Settled | p99 while moving |
|---|---|---|---|---|---|---|
| Dam, 0.79 km2 | 6.29 | 6.52 | 6.49 | 6.57 | 6.57 | 7.4 at most |
| Lake up 2 m, 0.62 km2 | 6.01 | 6.10 | 6.10 | 6.08 | 6.09 | 6.7 |
| Trench | 6.57 | 6.72 | 6.72 | 6.75 | 6.87 | 7.2 |
| Big dam, 1.02 km2 | 6.19 | - | 6.40 | - | 6.55 | 6.7 |

* No frame over 16.7 ms in these runs. An earlier run of big and trench had single frames of about 1.2 s (GPU time too), and
  dam and flat some of 41 to 62 ms. They did not come back; other agents were working then, but the cause was not looked into.
* Still frames include the patched tree shaders; their cost against the originals was not measured.
* Setting the flood texture on the tree materials every frame went with about 3 ms more CPU. Set it once, move only the level.

| Search, main thread, ms | First `probe_lake` | Repeated | `create_lake` |
|---|---|---|---|
| Dam, 0.79 km2 | 71 | - | 19 |
| Big dam, 1.02 km2 | 113 to 119 | - | 69 (one run) |
| Ring, 0.90 km2 | 79 | 4 | 10 |
| Ring, 1.89 km2 | 137 | 9 | 19 |
| Ring, 2.75 km2 | 194 | 13 | 28 |

The game's limit is 3 km2. `big` spills at 1.02 km2, so round walls on even ground were used (`--survey=search`). First searches
take far more than a frame, which supports W3's worker. Reach map (GDScript, prototype only): 45 to 54 ms.

## Launcher
* `watch_water.cmd`: visible window with buttons. **It holds the tools/dev.sh lock while open (30 minutes at most), so agents'
  builds and Godot runs wait for it.** Close it when done.
* Checked off-screen only: `set DEV_WINDOW=off`, then `watch_water.cmd -- --watch=test`. Starts, all three scenes play, a
  return to the dam works. Never opened visibly; the buttons were called from code, not clicked.

## Since (w1c)
* Fixed a parse error at `_run` (`return await` in a void function) that stopped the prototype from loading at all.
* `_stream_all` now waits for all streaming (up to 120 s) before the lake is made. Streaming took 11.9 s in flat, just
  under the old 12 s limit. **This did not fix the bare basin.**
* The off-screen check (`-- --watch=test`) runs all scenes with no script errors and now also shoots `watch_*_start.jpg`.

## Next
1. **Fault still there: "Lake up 2 m" in the launcher starts with the basin bare of trees** (fine in `--record`).
   Checked: also bare with the flat scene alone, with 0 pending, and with the flood rule in the tree shaders switched
   off. So the trees are really not there, not hidden by the shader; 41 regions were held. Untried idea: the interactive
   camera (`_go` uses `camera.jump_to`) makes vegetation rebuild cells after the lake exists. Test by using `_aim` with
   `camera.controlled = false` for flat. If so, restore the controls only after the scene, or have W3 give the
   vegetation a way to ignore a lake while it fills.
2. White streak on a trench bank, also dry: probably the terrain shader's wave run-up foam and wet film (above_sea about
   0 to 0.5 m), which the bank slopes cross; not tested, and outside the prototype's folder.
3. Undergrowth and ground cover close to the camera may still go early; not looked at.
4. Then the owner judges.

Commands: `DEV_TIMEOUT=420 tools/dev.sh godot res://dev/proto_water/proto.tscn -- --record=dam,flat` (then `big,trench`);
`--survey=dam,flat,trench` for stills, `--survey=sites` for trench places, `--survey=search` for search times.

## For the owner
Run `docs/planning/w1/watch_water.cmd` (double-click). A window opens after a short load; each button plays a scene over
that many seconds. The first press of a scene takes a while to prepare. Close the window when done (agents' Godot runs
wait while it is open). Judge **Dam** and **Trench**; in "Lake up 2 m" the missing trees are a known fault.

**Question: does the water look real enough while it fills, or does it look fake? If fake, what gives it away?**

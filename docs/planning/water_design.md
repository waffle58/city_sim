# Water: which approach, and why

> Owner, 2027-01-01, after this study: predictable but a hazard if not cared for; no spring object or water infrastructure;
> dams far back burner; old saves need not load. Current choices: [architecture decisions](architecture_decisions.md) D9, D10.

Design study, 2027-01-01. Nothing was built or run for it.

Marks: **read** = seen in the code or a project document; **measured** = from our map file or an earlier measurement in
the docs; **estimate** = worked out on paper; **guess** = not verified.

## Recommendation

**Connected water, animated.** Work out where water ends up from the ground (fill a basin to its rim, spill, run on to
the next), then show it getting there over a few seconds. No fluid simulation. The existing lake code already does the
hardest part of this.

Settle it with one cheap prototype before building: a dam filling and a trench flooding, on the real map, judged by the
owner (see "The prototype").

**One thing to clear up first: there is no physics water in the game today.** No shallow-water, fluid or compute code
exists in `crates/` or `godot/` (read, searched). So whatever felt laggy was something else, most likely the water map
views. That lag is not evidence for or against physics. The evidence against it is below, on its own merits.

## What is in the code today

| Water | How it works (read) | Reacts to digging? |
|---|---|---|
| Sea | One flat disc at y = 500 that follows the camera. Sea is "any ground below 500" | Yes, wrongly: shows in any low spot, connected or not |
| Map lakes (16) | Fixed outlines from the map file, drawn once at load | No |
| Map rivers (328) | Fixed ribbons with a fixed surface, drawn once at load | No |
| Player lakes | A spot and a level are saved. The shape is searched again at 2 m after each terrain stroke: fills, drains, finds its rim | Yes |
| Player rivers | Path, width, depth and a surface worked out once. The bed is a terrain edit | No: the surface stays when the ground changes |
| Flow | Formulas for direction, speed and m3/s, shared by game and shaders | Ports of player lakes only |

So a dam across a river does nothing by itself today. A player can raise a wall and then place a lake behind it by hand.
The river keeps running at its old level on both sides.

### Why it may lag

| Suspect | Evidence | Status |
|---|---|---|
| Water flow and depth map views | `arrow_field.gd` samples a 36 x 36 grid in one frame. A dry cell can cost 21 lookups, so up to about 27,000 script-to-Rust calls whenever the camera moves a grid step | Read; the lag itself not profiled. **Most likely cause.** Fix: one bulk call in Rust |
| Lake search on the main thread | `refresh_lakes()` runs inside the render sync after a stroke. The lake tool also searches, twice, when the pointer rests. Measured: 18 ms for a 0.35 km2 hollow. At the 3 km2 limit that is about 150 ms a search (estimate) | Read; a visible hitch is likely with big lakes |
| A lake that stands below its chosen level | It is searched again after any edit within about 2 km | Read |
| Any river change rebuilds every drawn river on the main thread | `player_rivers()` in `render/water.rs` | Read; cost not measured |
| Water shaders | Several layers of texture reads per pixel. Measured earlier at 0.2-1.1 ms of a 1.5 ms budget, before the last shader change | Unlikely; remeasure |

### Why it clips or shows where it should not

| What the player sees | Cause |
|---|---|
| Inland pits below sea level fill; water "underground" in road cuts below 500 | The sea disc has no idea what the sea can reach (read) |
| No lake can be made in such a pit | `lake_spot_problem` and the lake search use the same "below 500" rule (read) |
| A trench dug from a river or map lake stays dry | Neither is worked out again (read) |
| A floating edge of water beside a dug bank | River ribbons reach 1.6 m under the bank and map lakes 3 m. Dig the bank away and that edge is bare (read; look not checked) |
| Narrow trench water vanishing from afar, or a lake showing past a thin wall | Distant ground averages edits over larger texels, so a narrow trench gets shallower and a thin wall lower (read; look not checked) |
| Ragged water in very narrow trenches | The ground has a point every 2 m. A trench under about 4 m wide can fall between them (read; look not checked) |

## The map in numbers

| | |
|---|---|
| Playable land | 40 x 40 km. 400 million cells at 2 m, 25 million at 8 m |
| Rivers | 58 rivers (538 km) and 270 streams (457 km). 40 % of their length is under 4 m wide, 57 % under 8 m (measured) |
| Flow | Median 1.4 m3/s per river at its strongest point, largest 174 m3/s (measured from the map's widths, depths and speeds) |
| Lakes | 16. The largest is 30 km2, ten times the limit of the lake search (measured) |
| Land below 500 m not joined to the sea | At 8 m: 10 patches, only one larger than 30 cells. That one is 25 km2, probably the bed of the largest lake (measured; location not checked) |
| Budget | 60 fps on an RX 580: water 1.5 ms GPU, all VRAM 3.5 GB (read) |

The flow figures decide a lot. A reservoir of 1 km2, 5 m deep on average, takes **8 hours** to fill from the largest river
and **41 days** from a median one. Real flow is far too slow to watch. Any approach must speed filling up by hundreds
to thousands of times, or fake it.

## The options

* **A. Physics everywhere.** A shallow-water or pipe simulation on a grid over the whole map, on the GPU. This is the
  Cities: Skylines way.
* **B. Physics in a window.** The same, only in a few km around the camera or the last edit.
* **C. Connected water.** Basins fill to their rim and spill; rivers are links between basins; springs feed them. Solved
  at once when the ground changes, then animated.
* **D. Hybrid.** C decides the result. A small local simulation near the camera only adds waves, surges and splashes.

### How they compare

| | A. Everywhere | B. Window | C. Connected | D. Hybrid |
|---|---|---|---|---|
| **Feels like** | Alive: surges, sloshing, floods. Also slow to settle and hard to predict | The same near the camera. Water elsewhere freezes or jumps when the window moves | Calm and predictable. Result shown before the click, then fills in seconds. No surges or flood waves | C, plus life close up |
| **GPU** | At least 10 ms per step at 8 m (estimate: 100 bytes a cell at the card's peak rate). Affordable only spread out at real-time speed, where a dam takes hours | 4 km at 8 m: about 0.1 ms a step, but about 28 steps a frame to fill that reservoir in 30 s: about 3 ms. At 2 m: about 1.6 ms a step | Nothing new beyond a mask lookup and a level | C plus roughly 0.5-1 ms when active (guess) |
| **CPU** | Low, but the game must read water back from the GPU, some frames late | Same, plus handing over at the edges | Short searches after an edit, on a worker thread: 20-150 ms, not felt as frame time | As C |
| **Memory** | About 0.6-1.2 GB at 8 m (estimate). Impossible at 2 m: 10 GB and more | 25-200 MB | Under 10 MB for a normal search, up to about 50 MB briefly | C plus about 50 MB |
| **Detail** | 8 m cells miss more than half the river length and every ditch | 2 m works in a small window only | 2 m, the same as the ground | 2 m |
| **Save** | The water itself: tens of MB before compression | Window state plus a rule for the rest | A few dozen bytes per lake, spring or dam; rivers also keep their course, as now | As C |
| **Undo** | Ground comes back, water does not. Needs 8-16 MB snapshots per step, or accept leftovers | Same | Exact: same ground and same objects give the same water | As C |
| **Dams** | Natural, but slow, and leaks at 8 m walls | Good inside the window | Fills to the gate or crest, then spills. Drowned area known beforehand | As C |
| **Trenches** | Flow in by themselves; need 2 m cells | Good inside the window | Reached by a search; the front is animated along the trench | As C |
| **Clipping** | Thin films and stepped shores to hide | Same, plus window edges | A flat level meets the bank exactly, as lakes do now. Joins between lake and river need care | As C |
| **Testing** | Hard: depends on timing and the graphics card | Hard | Easy: plain Rust unit tests | C easy, extra part by eye |
| **Risk** | Very high | High | Low to medium | Medium; can be added later |

Notes:

* B looks tempting, but the window is exactly where its trouble is: a river that crosses its edge, a dam whose lake is
  larger than it, and a city whose water depends on where the camera was.
* C gives up real flood waves, tides and water piling up against a wall. Floods can come later as an event that raises
  levels for a while.
* D does not have to be chosen now. C must exist first either way.

## How connected water would work

1. **Every body of water is a basin, a river or the sea.** A basin has a level and a rim. A river is a chain of points
   with a falling surface. They are linked where they meet, and where a basin spills.
2. **Dry unless reached.** Ground below sea level is wet only if the sea reaches it, or if it was sea on the untouched
   map. So an inland pit is dry, a trench from the coast floods it, and closing off a bay keeps the bay wet.
3. **A spring is a water spawn point** with a rate. Its water runs downhill, fills each hollow to the rim, spills and goes
   on until it meets a river, a lake, the sea or the edge of the map. That is the "smart flow". The lake search already
   finds the rim and the way out, so this is mostly repeating it. New channels get a shallow bed so that the water sits
   in the ground. The bed should be derived, as road grading is, and not recorded as a player's edit.
4. **A wall across a river makes a lake.** When raised ground cuts a river, the water behind it rises to the lowest way
   round or over, then runs on.
5. **A trench below a river's surface fills** to the level at that point. If it leads further down, part of the river takes
   it. How much is a simple rule, not physics.
6. **Map water joins in only when touched.** Small map lakes and rivers become live when an edit reaches them. The few
   lakes over 3 km2 act like the sea: fixed level, they flood what is dug to them, and do not drain.
7. **The game knows the end state at once; only the picture takes time.** Roads, trees and saves use the end state.

### Animation is nearly free

The water shader already fades out where the surface is below the ground (read). So the final, larger sheet can be drawn at
once and its height moved from the old level to the new: the shoreline creeps up the valley by itself. Two numbers per
texel stop water showing early in hollows it has not reached: the level at which water gets there, which the search
already stores, and the distance along the water, which makes a front run down a trench. Both fit one small texture, about
4 MB at most, kept only while something moves.

### Masking the sea

Deliver "the sea does not reach here" as one more byte layer next to the ground heights the GPU already gets (about 2.4 MB
in all). It then streams and blurs with the ground. This replaces the single bounded texture suggested in
[WATER_TOOLS](../WATER_TOOLS.md), which would not cover two pits far apart.

### Where the real difficulty is

* **Joins**: a level lake meeting a sloping river, and a river split in two. Most visual faults will be here.
* **Merging**: two lakes rising into one. Today this is refused ("This would flood another lake").
* **Map rivers** share meshes by 1 km square, so a cut river means rebuilding those squares on a worker.
* **Distant views**: narrow trenches and thin dams need the same protection that narrow map rivers have now.
* **Tunnels**: one height per spot cannot say "dry tunnel under water". Tunnels need their own way to hide water inside them.

## Steps

S = one sitting in one area; M = several files with tests; L = several areas, the largest single jobs. W numbers refer to
the superseded 0.06 plan; the current ids are in [next_update_plan.md](next_update_plan.md).

| # | What | Size | Done when |
|---|---|---|---|
| 0 | Prototype (below). Separately, fix the map-view lag: bulk lookup | S + S | The owner has chosen; panning with the view on adds no frame over 16.7 ms |
| 1 | Dry unless reached: sea mask for picture, lakes, camera, roads (W1) | L | A pit is dry, a trench floods it, filling the trench dries it |
| 2 | Searches on a worker, and animated levels and fronts (W5) | M | A 3 km2 lake changes with no frame over 16.7 ms |
| 3 | Handles: drag a level, edit drawn rivers, right-click removes (W2, W4) | M | One undo each; shoreline shown while dragging |
| 4 | Map lakes and rivers become live: breaches, cut rivers, no bare edges | L | Digging or walling any map river gives sensible water |
| 5 | Dams: two clicks, gate height, flooded roads and trees counted, spillway (W7) | L | Fills, spills, drains when removed, survives save and load |
| 6 | Springs and smart flow | M | A spring on a hillside reaches the sea through two hollows |
| 7 | Looks: white steep rivers, bank foam, spill foam (W6) | S | Contact sheet approved |
| Later | Local waves near the camera (D); floods as an event | L | Only if the owner misses them |

Steps 1 and 2 are needed whatever comes after. If the session runs short, cut from the bottom: 6 can wait, 4 and 5 are
what the owner asked for. Saves change once, for dams and springs (version 27); older saves still load, but pits that used
to show sea would be dry.

## The prototype

Question: **does settled water that is shown filling feel like water, or does it feel fake?** Everything else can be worked
out on paper; this cannot.

* One test scene on the real map, throwaway code, nothing in the save or the tools.
* Scene 1, dam: raise a wall across a valley, search the basin with the existing code, draw the final lake and move its level
  up. Try 3, 10 and 30 seconds.
* Scene 2, trench: dig from the sea to an inland pit and run a front along it.
* Also record: search time for a lake near 3 km2, and frame time while it moves.

| Result | Then |
|---|---|
| The owner likes it | Build C |
| Likes it, but it looks too calm close up | Build C, plan D for later |
| Feels fake at any speed | Build the same valley with a 512 x 512 GPU simulation (M) before deciding on B or D |

## Questions only the owner can answer

1. **What exactly felt laggy as "physics water"?** The map views, placing lakes, the look of rivers, or another game?
2. **Is water a tool or a hazard?** Predictable and never surprising (C), or should it be able to flood a city by accident (A, B)?
3. **How long should a dam take to fill?** A few seconds, or in game time so that it matters when it is built?
4. **Should a dammed river run low downstream** while the lake fills, or is that only a nuisance?
5. **Springs: in normal play or only in a sandbox or map editor?** Free, or at a cost?
6. **When a bay is walled off, should the land stay wet** until drained with a pump, or dry out at once?
7. **May players drain or dam the map's own large lakes and rivers**, or are the big ones fixed landmarks?
8. **Must dams make power in this update**, or is the water side enough for now?

Suggested answers if none come: 2 a tool, 3 about 10 seconds, 4 yes as a picture only, 5 normal play, 6 stays wet, 7 rivers yes
and the largest lakes fixed, 8 not yet.

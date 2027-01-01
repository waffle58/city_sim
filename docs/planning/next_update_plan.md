# Next update: First City (0.06 to 0.09), 43 projects

Compiled 2027-01-01. Replaces the 0.06 step plan. Sources: [owner feedback](../FEEDBACK_beta.md) (highest authority),
[legacy city](legacy_city.md), [water design](water_design.md), [research pool](../research/next_update/INDEX.md),
[COVERAGE](../COVERAGE.md), [BACKLOG](../BACKLOG.md), [architecture decisions](architecture_decisions.md). Tracks, milestones and waves: [roadmap.md](../../roadmap.md).
Nothing was built or run for this plan. Causes marked **guess** must be reproduced before fixing.

## Size of the overhaul

Method: git, `master..4e787c9` (first commit of `overhaul`, 2026-12-31, to the beta), then distinct deliverables listed
from the checkpoint commits, the 21 "done" rows of the COVERAGE overhaul table and the handover's end states. The count
of deliverables is a judgement, since three early checkpoint commits each hold many.

| Measure | Overhaul |
|---|---|
| Commits | 37 (40 with the three planning commits after the beta) |
| Code files changed (rs, gd, shaders, py, sh) | about 285 |
| Code lines | about +37,800 / -15,600 |
| All files (with assets and docs, to branch head) | 805 files, +42,500 / -17,400 |
| **Projects** | **40** |

The 40: (1) map bake, (2) 40 km map format, (3) clipmap terrain, (4) ground materials, (5) sun, sky, haze,
(6) clouds and weather, (7) street lamps, (8) sea, shore, underwater, (9) map rivers and lakes, (10) lake tool,
(11) flow data, (12) river and canal tool, (13) far canopy, (14) near trees and detail levels, (15) ground cover,
(16) wind sway, (17) tree tool, (18) editable map highways and start spur, (19) elevation and bridges, (20) earthworks,
(21) curve handles and guides, (22) junction markings and right-hand traffic, (23) road bug fixes, (24) terrain brush
with undo and redo, (25) select and bulldoze, (26) menus and title map, (27) tool rail and glass panels, (28) road type
editor, (29) map views, (30) photo camera, (31) camera framing, (32) autosave and recovery, (33) graphics presets and
performance, (34) run-all tests, (35) release export, (36) planning sheets, (37) asset import, (38) research,
(39) sources and credits, (40) repository mirror and records.

## This update: A 16, W 7, M 6, B 8, C 6 = 43

40 to match the overhaul, plus A14-A16 added by the owner's light bug and weather tool.

Sizes: **S** one agent under about 50k context; **M** one agent to about 100k; **L** two agents in turn.
Priority: **must** (release blocks), **should**, **cut** (cut first). Model "opus" means opus / high unless said.

### Agreed names and save versions

Current save version 26 (`crates/sim/src/save.rs:15`), loads 17 and up. One claimer per number, landing in this order.
**Old saves need no compatibility** (owner): no migration code; a loader may refuse older versions with a message.

| Save | Claimed by | What it adds | Release tag when its wave passes |
|---|---|---|---|
| 27 | A10 | households, id-range shards, event switches | `0.06-27-Foundation-PreAlpha` |
| 28 | M6 | prop and ground-cover edits, outside connections, medians | (with 29) |
| 29 | W6 (W7 reuses it) | headwater mask, basin inflow and capacity, "dry unless reached" | `0.07-29-LandAndWater-PreAlpha` |
| 30 | B1 (B2-B8 reuse it; fields optional) | lots, buildings, homes, jobs, money, vehicles | `0.08-30-Trunk-PreAlpha` |
| 31 | C4 | tunnel holes; C2 service buildings | `0.09-31-FirstCity-Beta` (the release) |

If a claimer is cut, its number is skipped, not reused.

### Rules

Main session only delegates, checks, commits and pushes. 4 agents ideal, 5 most. One step per agent, hand back near 100k.
Opus for multi-system work, haiku (medium or high) for chores, little sonnet. One Godot GPU run at a time
(`tools/dev.sh` lock). One owner at a time for `sim.rs`, `save.rs`, `terrain.rs`, `game_ui.gd` (marked **own:**).
Every world action: one undo step, survives save and load (same version), says why when refused. New object kinds ship with their far
version and a frame budget.

## A. Repair the foundation (16)

### A01 Editor UI off screen, and the launcher
must, M. game-builder, opus / medium. After: none.
* Exists: `godot/project.godot` (1920x1080 base and window override), `godot/app/quality.gd` `apply_window()`,
  `_apply_ui_scale()`; `dev/tests/viewport_test.gd` passes because it never runs embedded or larger than seen.
  `Play.cmd` opens `target/export/CitySim.exe`.
* Build: reproduce loading from the editor (log window size, screen usable rect, `Engine.is_embedded_in_editor()`).
  Cause is a **guess**: embedded Fixed Size renders 1920x1080 in a smaller panel. Smallest fix. Keep `Play.cmd` and
  make it say when the export is older than the source. [Research](../research/next_update/05_comforts_and_ui.md).
* Verify: by eye in the editor; test case for a window larger than the screen.

### A02 Map views: wind empty, water flow lags
must, M. game-builder, opus. After: none.
* Exists: `ui/views/arrow_field.gd` (`_wet()` drops all wind samples, **read**; up to about 27,000 script-to-Rust calls a
  frame when the camera moves, **guess** for the lag), `wind_view.gd`, `water_flow_view.gd`, `bridge/src/api/lakes.rs`.
* Build: depth test only for water views; one bulk flow query; legend with units. Terrain-aware wind speed is cut (see
  extras).
* Verify: each view changes the picture against off; panning with flow on adds no frame over 16.7 ms.

### A03 Frame rate and hitches
must, M. world-builder, opus. After: A02.
* Exists: `dev/bench.tscn`; views 73-205 fps, fly-through p99 24.3 ms; 33 fps seen 4 s after a new city (unexplained).
* Build: measure exe new city at 4 s and 30 s, fly-through, 300 m brush; fix what is cheap, record the rest. Also remeasure
  water shaders and `player_rivers()` rebuild in `render/water.rs`.
* Verify: before and after bench runs in `captures/`.

### A04 Code review and open faults
must, M. reviewer, opus, read-only. After: none.
* Exists: [BUGS](../BUGS_2027-01-01.md), [CRASH](../CRASH_2027-01-01.md), `unwrap` list in [BACKLOG](../BACKLOG.md).
* Build: review `master..overhaul`, roads and saves first; confirm open bugs (ramp wedge, driver crash; ignore problems that only old saves have, such as
  asymmetric and one-way roads). Findings become fix notes for whoever next owns the file.
* Verify: each finding has file and line; closed or listed at A13's gate.

### A05 Clean temporary files and free storage
must, S. chores, haiku / high; the delegator deletes. After: none. **Nothing is deleted before the owner approves the list.**
* Exists (measured): `tools/mapbake` 4.1 GB (mostly cache), `target/release` 3.4 GB, `resourcetemp` 2.7 GB, git temp
  garbage 1.9 GB, `captures` 1.2 GB, `target/export` 1 GB, `backups` 1 GB, `saves` 0.7 GB; old `target/*.csmap` copies 0.4 GB;
  stale root docs (`BUGS.md`, `PLANNED_FEATURES.md`, `ROAD_*.md`,
  `token-saver.agent.md`).
* Build: a table of keep, regenerate (how), back up then delete. Back up through `overhaul-clean`; files over 100 MB need
  GitHub release assets or another place, and the repo is **public** (no private or third-party pictures). Verify a
  restore before deleting.
* Verify: `cargo test`, export and one map rebake input check still work; sizes before and after written down.

### A06 Reorganize code
must, L. opus, two agents in turn. After: A02, A04. **own: sim.rs, roads.rs, terrain.rs, game_ui.gd** for its wave; no other
code agent in those areas.
* Exists: `roads.rs` 3,100+ lines, `terrain.rs` 1,900, `sim.rs` 1,450; dev spawn and dead site code.
* Build: move into modules with no behaviour change; remove scrap and unused code; `docs/ARCHITECTURE.md` updated. Road
  profiles lose nothing.
* Verify: `tools/dev.sh test`; diff is moves and deletions.

### A07 One id rule
must, M. opus. After: A06. **own: sim.rs**. (legacy L1)
* Exists: `next_civ_id` never reused; id lookups scan lists (`sim.rs`, `bridge/src/api/citizens.rs`); roads have id-to-row maps.
* Build: id-to-row maps, a Rust type per id kind, type tag reserved, coded public id as a display function (restore idea
  from `6731d83^:crates/sim/src/simc.rs`).
* Verify: no id scans left; seed tests pass.

### A08 Households rebuilt
must, M. opus. After: A07. **own: sim.rs**. (L2)
* Exists: packed member list; pairing cost grows with the square; load checks are partial.
* Build: household rows with members and a `home` slot; two-way checks on load; surname-by-id kept, the dead keep names.
* Verify: 100,000 people pair and die in linear time (test).

### A09 Ticks split into systems
must, M. opus. After: A08. **own: sim.rs**. (L3)
* Exists: one switch `sim_events_enabled` returns early from `Sim::tick` (`sim.rs:404`).
* Build: ordered systems (move, drift, couples, deaths, arrivals), each with its own switch and a slice of people per tick.
  Event numbers never renumbered. Events stay off. Old cities stay off until asked.
* Verify: old seed tests pass or are re-recorded with a reason.

### A10 Compact columnar shards [save 27]
must, L. opus. After: A08. **own: save.rs**.
* Exists: readable sharded folders with atomic swap (`save.rs:268-371`); rows move between shards; `save_world` on the main
  thread (`bridge/src/lib.rs:190`).
* Build: binary columns, shard = id range, slow (identity) and fast (state) files apart
  ([D3](architecture_decisions.md)); write only changed shards (link the rest); households and sites sharded; copy then
  write on a worker; a console dump to text. No loader for older versions. Name lists locked or versioned.
* Verify: one changed person rewrites one citizen shard; round trip is exact; kill during save recovers; size and time
  of 1M rows written down.

### A11 Routes that scale
must, L. opus. After: A09. **own: sim.rs**. (L5)
* Exists: `pathfinding.rs`, sidewalk geometry in `sample_route`, a point every 2 m, every road edit drops all routes.
* Build: route queue with a per-tick budget, routes as road ids, points only near the camera, grid node lookup, walker
  speed, height on bridges. This is the base for cars (B7).
* Verify: an edit reroutes only affected people; 10,000 walkers benchmark.

### A12 Who is this person
must, S. game-builder, opus / medium. After: A08.
* Exists: `godot/ui/inspector.gd:43` shows name, alive, born here; bridge already sends EQ, aptitude, gender.
* Build: id (coded or plain), EQ, aptitude, household and partner, click to jump; living and dead.
* Verify: `menu_test`; picture.

### A13 Scale run and foundation gate
must, S. chores, haiku / high. After: A10, A11.
* Exists: console city (`cargo start`), flat world only (`runner/src/main.rs:260`).
* Build: 10k, 100k, 1M people: tick, save, memory, written to `docs/`. Everyone is simulated individually (no crowd), so
  these numbers set the population the game can promise and the wake-up and route budgets.
* Verify: numbers recorded; A04 findings closed or listed. Gate for track B.

### A14 Sun bleed on open and felled ground
must, M. world-builder, opus. After: none.
* Owner: god rays and through-canopy light are too strong in some flat areas and follow the region, not the trees, even
  where forest was felled. Rays there must come from the sun, directionally.
* Likely cause (**read, not reproduced**): "in a wood" is the map file's baked tree-cover raster, set once
  (`world/terrain/terrain_renderer.gd:185-190`, `forest_cover`), and `in_wood()` (`world/sky/canopy_light.gdshaderinc`)
  never asks about cleared ground or felled trees, unlike the far canopy (`world/vegetation/canopy.gdshader:40,59`,
  `terrain_control` alpha). Where it says wood, the ground gets 1.8 x sun plus a glow (`terrain.gdshader:278-282`, also
  roads and plants). The beams (`world/sky/god_rays.gdshader`) switch on from the raster value at the camera only and add
  light along the view ray from a repeating gap picture, with no test for a crown, shadow or hill in the way.
* Build: a live wood value (raster minus cleared and removed trees) for all users; beams sampled where the ray really is
  under crowns and lit along the sun direction, faint away from the sun; tune strength on flat ground.
* Also check: the screen-space shafts gather open sky, so a flat open horizon with a low sun may be too bright (**guess**).
* Verify: before and after pictures at a flat meadow, a felled patch, a standing wood, sun ahead, side and behind.

### A15 Weather and time dev tool
must, L. game-builder (panel, wind data) then world-builder (shaders), opus. After: A14.
* Exists: weather is three presets (`app/quality.gd` `WEATHER_NAMES`, `world/sky/sky.gd` `COVER`, `SUNLIGHT`, `WIND`);
  one wind direction for the whole map (`sky.gd` `WIND_TOWARD`, also used by the wind view); time from `app/main.gd`
  `_update_sky`, with `fixed_hour`.
* Build: a developer panel, clickable, off in normal play: time of day with scrub and freeze, cloud amount and height of
  sun effect, wind direction and strength **by region** (a coarse grid blended between cells), plus exposure and haze
  readouts. One weather state read by sky, shaders, trees, water and the wind view. Room for rain later.
* Verify: each control changes the picture live; two regions show different wind; no frame over 16.7 ms while scrubbing.

### A16 Light that follows weather and time
should, L. world-builder, opus. After: A15.
* Build: ground and foliage colour from sun height and cloud: warm and golden only when the sun is low and unblocked,
  neutral at noon, flat and soft when overcast; ambient light from the sky of that moment; light passing through leaves
  and scattering in haze from the sun's direction. No region tints.
* Verify: contact sheet of 5 hours x 3 cloud states, ground and forest; views hold 60 fps.

## W. Water (7)

Approach: **connected water, animated** (fill to the rim, spill, run on), not a fluid simulation, unless the prototype fails.
Details, map figures and costs: [water design](water_design.md). There is no physics water in the game today.
Owner: predictable, but a hazard if not cared for (rain later); no water infrastructure and no spring object; natural
landforming only; dams far back burner. So basins and channels carry an inflow and a capacity from the start
([D9, D10](architecture_decisions.md)).

### W1 Prototype: dam and trench
must, S. world-builder, opus. After: none. Throwaway scene on the real map.
* Build: wall a valley and raise the lake level over 3, 10, 30 s; dig sea to an inland pit and run a front; record search and
  frame time.
* Verify: the **owner judges it**. "Fake at any speed" means a 512x512 GPU test before W2 onward is built.

### W2 Dry unless reached
must, L. world-builder, opus. After: W1, A06. **own: terrain.rs**.
* Exists: sea is one disc (`world/water/water_renderer.gd`); `flow.rs` and `lakes.rs` call any ground below 500 wet.
* Build: connected-from-sea mask (natural sea stays wet) used by picture, camera, flow, lake checks and roads; off the main
  thread; one byte layer beside the GPU heights.
* Verify: inland pit dry; trench floods it; filling dries it; pictures, no water under road cuts.

### W3 Water that visibly moves, and looks right
must, M. world-builder, opus. After: W2.
* Exists: lake search on the main thread (up to about 150 ms); `water_river.gdshader` turns white from about 5 % slope.
* Build: searches on a worker; animated level and trench front; rebuild only changed rivers; less white water and hard bank
  foam.
* Verify: a 3 km2 lake changes with no frame over 16.7 ms; contact sheet.

### W4 Handles for lakes and rivers
must, L. game-builder, opus. After: W2.
* Exists: `tools/lake_tool.gd`, `ui/lake_options.gd`, `api/lakes.rs`; `rivers.rs` plan and carve,
  `create_river(path, width, depth, id)`; no editing after placing.
* Build: hover, select, drag level, move points, width and depth, preview, right-click removes; one undo each.
* Verify: `lake_test`, `river_test`, cargo `rivers::`.

### W5 Map water becomes real: breaches and trenches
must, L. world-builder, opus. After: W3.
* Exists: 328 map rivers and 16 lakes drawn once at load; edges bare when a bank is dug; trenches stay dry; narrow trenches
  thin out in distant ground.
* Build: a touched map river or small lake turns live; trenches fill to the river or lake level with no bare or floating
  edge; protect narrow trenches and walls in far detail. Lakes over 3 km2 act like the sea.
* Verify: dig and wall any map river; 8 trench pictures near and far.

### W6 Natural headwaters and smart flow [save 29]
should, L. world-builder, opus. After: W5, M6 (save order). **own: save.rs, terrain.rs**.
* Build: a broad painted headwater area with a strength (no placed object, no fountain point); water gathers into rills,
  runs downhill, fills hollows and spills on until river, lake, sea or map edge, with a derived shallow bed.
* Verify: a hillside headwater reaches the sea through two hollows (unit test and picture); reads as natural ground.

### W7 Flood readiness
must, M. world-builder, opus. After: W6 (or W5 if W6 is cut).
* Build: a basin or river level can rise from extra inflow and fall back; flooded ground, roads and trees are shown
  beforehand; channel or bank shaping raises capacity. Driven by a dev-panel slider (A15) until rain exists.
* Verify: a 2 m rise floods the predicted ground and drains again; no frame over 16.7 ms.

## M. Map and world (6)

Map plan, later (no resources exist yet): spread them sensibly around the start, so fertile soil and the like are a short
reach away without everything being next to it. M1 and M5 keep such ground in mind.

### M1 Start area off the forest highway
must, M. world-builder, opus. After: M2. Owner accepted [start_proposed.png](start_proposed.png). **own: terrain.rs**.
* Exists: `highways/start.rs` picks a 90 m circle beside a highway (today near 6179, -12842; `start_area.json`).
* Build: proposed pad about 450 x 220 m around (-1550, -12340), Waatch valley, about 1 km from the beach and inland, spur
  off the valley road about 300 m. Hand-drawn polygon (not a circle), raised to about 4 m above sea (the floor is about 2 m),
  blended edges, wider polygon cleared of trees and junk. Stored as data, reproducible. Beach road untouched. New cities
  only. Redo `start_area.json` and sheets.
* Verify: new city starts there, dry, framed by the camera; road draws on the pad; pictures from 4 sides.

### M2 Highway network and outside connections
must, L. game-builder (mechanics), opus. After: A06.
* Exists: only trunk and "State Highway/Route" roads become editable (`mapdata.rs:188`, `highways.rs`), 8.7 m, 2 lanes, cut
  20 m inside the playable edge; map roads run on as scenery to about 25 km (playable edge 20 km, world 40 km).
* Build: realistic Washington State practice (check widths and medians in the WSDOT Design Manual first); a designation list adding more two-lane state highways (the forest valley road first); one or two big highways;
  every highway with an outside connection continues past the playable edge with no lane drop at the edge (wide enough not
  to bottleneck: default 2+2 on the big ones). Connection record: id, position, direction, lanes, reserved spawn slot, so
  that **overhaul #2** can end them far out of view with spawn points there. Not built now: those spawn points.
* Verify: `highway_test`; list of exits with lane counts; overview sheet; marked at the edge.

### M3 Big highways with grass medians
must, L. game-builder, opus. After: M2, A06.
* Exists: `median_width` reserved in the road profile (`roads.rs:117`), counted in width, not drawn.
* Build: median strip with grass (and barrier-free edges), junction and dead-end handling, profile editor control, a "Divided
  Highway" preset; terrain blend and bridges.
* Verify: cargo tests; junction contact sheet; old profiles unchanged.

### M4 Road presets, clean joins, roads see water
must, M. game-builder, opus. After: A06.
* Exists: presets Local Street, Avenue, Boulevard, Highway (`roads.rs` `default_profiles`); Rural Road only from
  `start.rs`; `road_tool.gd` `_blocked_by_water` ignores rivers.
* Build: Rural Road in every city (11 ft lanes, gravel shoulders); every preset pair joins; refuse or require a bridge over
  rivers; cost, length, grade readout and reason at the cursor.
* Verify: `tools_test`; contact sheet of all preset pairs. [Research](../research/next_update/03_roads_junctions.md).

### M5 Grassland from land cover
Also remove painted paths that follow a city street grid (owner screenshot, 2027-01-01: a grid of pale streets bleeding
into a yellow-green wash inland of a beach). Keep winding forest trails and road traces; those look good.
must, M. world-builder, opus. After: none (python bake; the csmap is not in the public repo, so back it up first).
* Exists: `tools/mapbake/cover.py` reads ESA WorldCover; `mapssources/WashingtonLandCover` (GAP/LANDFIRE);
  `colorsat.png`, aerial tiles.
* Build: find natural grasslands, meadows and farms; convert artificial farmland to natural grass plains; add more
  believable patches near the start (faking is fine). Rebake ground materials and trees; no terrain height changes.
* Verify: before and after overview; frame time unchanged.

### M6 Prop and ground-cover brush [save 28]
must, L. world-builder (scatter, data) then game-builder (tool), opus. After: A10. **own: save.rs, game_ui.gd**.
* Exists: `world/vegetation/scatter.gd` places driftwood, logs, stumps, boulders by hash; `forest.rs` holds planted and
  removed trees; tree brush UI (`tools/tree_tool.gd`).
* Build: brush that clears or adds driftwood, trunks, boulders and junk, and optionally removes or adds grass; density and
  size; undo; edits saved as masks, not lists of every prop.
* Verify: save, load, undo; 300 m brush with no frame over 16.7 ms.

## B. Trunk: basic city mechanics (8), slowly, on legacy code

Start only after A13. Each step proves itself in the console city and tests before Godot. Minimum design:
[city basics](../research/next_update/07_city_basics.md), [legacy order](legacy_city.md).

### B1 Lots and zoning [save 30]
must, L. game-builder (mechanics), opus. After: A13, M4. **own: save.rs**.
* Exists: `Site {id, pos, kind}` type, save and bridge buffer, list always empty.
* Build: lots from road frontage with ids from road ids (seeded, regenerable); paint and erase homes, shops, work; refuse
  slopes and water; `Site` gains lot, road, capacity.
* Verify: cargo tests for stable ids across road edits; `tools_test`.

### B2 Buildings, one coastal town set
must, L. world-builder, opus. After: B1.
* Exists: nothing; [research](../research/buildings.md) (some crates are GPL: do not use).
* Build: procedural houses, shops, sheds from lot id and seed; far version and frame budget first; nothing on the main thread.
* Verify: 2,000 buildings hold 60 fps; picture sheet; assets in `SOURCES.md`.

### B3 Households arrive and live somewhere
must, M. opus. After: B1, A08. **own: sim.rs**.
* Exists: growth by food and a 50-person cap.
* Build: households arrive by an outside connection (M2) when a home is vacant; food and cap go; population in the figures box.
* Verify: seed test; city grows and stops at vacancy zero.

### B4 Jobs, trips and one clock
must, L. opus. After: B3, A11. **own: sim.rs**.
* Exists: no job code anywhere; two clocks (`godot/app/main.gd:210` and sim ticks).
* Build: job is a person id held by a site, with a shift; needs, leisure, home, work and shop trips on sidewalks; people
  wake on their next due event ([D2](architecture_decisions.md)); the day clock moves into the sim; aptitude affects job
  fit. EQ is the economic quotient
  ([derived definition](architecture_decisions.md)): EQ is economic capacity: driven by the job (job by aptitude), never by spending; civilians hold no money.
* Verify: commute happens on schedule in tests; save and load mid-trip.

### B5 Events on again
must, M. opus. After: B4, A09. **own: sim.rs**.
* Build: drift, couples (may share a surname, a small seeded share differ; other pairings a small share), then age-based
  death, with arrivals replacing the dead. Births, children and roommates later. EQ weights couples and drifts daily with work and home
  ([derived definition](architecture_decisions.md)).
* Verify: 100 years in the console city stays alive; invariants hold.

### B6 Money and demand
must, L. game-builder, opus. After: B3. **own: game_ui.gd**.
* Exists: figures box shows dashes (`godot/app/modules.gd`).
* Build: whole-number money, build cost on the preview, upkeep, tax per zone type, monthly balance, sandbox switch; three
  demand bars from vacant homes and open jobs with reasons.
* Verify: unit tests for totals; no-money blocks building, not the sim.

### B7 Vehicles
should, L. opus. After: A11, B4.
* Exists: `lane_point`, `default_lane`, `lane_connections`, `dead_end.rs`; never any moving cars.
* Build: car with id owned by a household; lane following and junction curves; draw budget first, debranded models; every
  trip belongs to a person, and far from the camera it is timed, not driven.
* Verify: 1,000 visible cars within budget; no car off its lane.

### B8 Junction control and queues
should, M. opus. After: B7, M3.
* Build: stop, yield and fixed-cycle signals; do not enter unless the exit has room; cost in routing; traffic view.
* Verify: a four-way at load does not gridlock in a 10 minute run.

## C. Branches and leaves (6)

### C1 First minutes, notifications, info views
should, M. game-builder, opus / medium. After: B6.
* Build: skippable checklist (road, zone, first tax report), icons on troubled buildings, mood and zone views. No key hints.
* Verify: new city to first house within about a minute; layout tests.

### C2 Utilities and first services
should, L. opus. After: B3.
* Build: roads carry power and water; plant, pump, outlet; shortage by connected road component; clinic, school, fire as
  coverage along roads, no service vehicles.
* Verify: unit tests; views.

### C3 Roundabouts and slope smoothing
should, L. game-builder (mechanics), opus. After: M4.
* Build: click a node, size slider (27-55 m), yield lines, refusal reason; select a run, cap the grade, terrain follows
  (`roads/earthworks.rs`).
* Verify: cargo tests; pictures; undo restores.

### C4 Tunnels and underpasses [save 31]
cut, L. world-builder then game-builder, opus. After: W2. **own: terrain.rs, save.rs**.
* Exists: underpasses refused (`b235d51`).
* Build: hole mask at portals only, closed lined bore, minimum cover, refusal under water; ground, picking, trees and far
  detail respect it. [Research](../research/next_update/04_tunnels_underpasses.md).
* Verify: portals from 8 angles, save, load, undo, bulldoze.

### C5 City comforts
should, M. game-builder, sonnet / medium. After: A01. **own: game_ui.gd**.
* Build: rename, save as, delete, recentre on start, continue last; key rebinding and minimap only if cheap (else drop).
* Verify: `menu_test`, `persistence_test`.

### C6 Release and records
must, M. game-builder opus, then haiku. After: all.
* Build: `tools/dev.sh test`, 12 views on the RX 580, export, run exe, editor and `Play.cmd`;
  UPDATES, COVERAGE, HANDOVER, `SOURCES.md` gaps.
* Verify: all "done when" lines in roadmap.md.

## Cuts, in this order

C4, C5 minimap and rebinding, B8, C2, C3, B7, W6, A16, C1. Never cut A01-A15, W1-W5, W7, M1-M6 without asking the owner.

## Extras, not counted (only if everything else is done)

Terrain-aware wind speed field, grid and parallel road modes, shore reshaping and wetlands, family trees and graveyard,
school and careers, children and roommates, dams (far back burner), buses, named shops, share a family as a file, junction lane connector, replace tool, spawn points at
far highway ends (overhaul #2).

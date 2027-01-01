# Gap audit, 2027-01-01 (second pass: code search and existing captures; nothing built or run)

## Exists now
Terrain, water, sky and weather, forest and meadow; menu, pause, autosave, quit prompt, saved clock; road types editor; road,
select, bulldoze and terrain tools with undo; highways and start area in new cities; lane-level junctions and earthworks in the sim;
debug paths in the developer overlay; painted markings. Uncommitted and in flight: lake tool, raised roads with piers or banks,
underwater look, god rays, impostor hulls.

## Ranked tasks
Lanes: world = world-builder (opus); UI = game-builder, `godot/ui` and `app` (sonnet); mechanics = game-builder, `tools`, `sim`, `bridge` (sonnet).

| # | Task (why) | Lane | Model / effort |
|---|---|---|---|
| 1 | Run `tools/dev.sh test` on a quiet tree; fix `tool_cost_test` and the `layout_test` failures (handover/persistence-tests.md). Never completed | mechanics | sonnet / medium |
| 2 | Junctions read as real: stop lines, crosswalks, turn arrows, rounded curb returns (none drawn; roadmap Next 2). Reuse `sim/src/junction.rs` and the legacy `pr-109-continuous-junction-geometry` and intersection branches on `sim_test` | mechanics | sonnet / medium; opus if geometry fails twice |
| 3 | Rural road look: narrow shoulders, ditch or cut bank, worn asphalt, no sidewalk on rural types (CRITIQUE roads 1-3) | mechanics (world for ground blend) | sonnet / medium |
| 4 | Finish raised roads: ramps and deck ends, draw and check map bridges, no clipping, save and undo test; then tunnels (terrain holes) | mechanics; world for holes | sonnet; opus for holes |
| 5 | Redo for roads and terrain (absent; UI spec puts it in the toolbar) | mechanics + UI | sonnet / medium |
| 6 | Visual check by eye of lake tool, underwater, god rays, raised road, trees off start patch | research | haiku / low |
| 7 | Toolbar icons get labels; left-edge overlays button visible; road grade and water depth overlays (UI_DESIGN) | UI | sonnet / medium |
| 8 | Road tools: slope smoothing, roundabout, lane and junction rules | mechanics then UI | sonnet / medium |
| 9 | Editable scatter and ground-cover paint (player-editable rule) | world then UI | opus / high |
| 10 | Rivers look like even ribbons: gravel bars, width and depth change; surf width at beach (VISUAL_TARGETS) | world | opus / medium |
| 11 | Forest ground 0.6 ms over budget, dim interiors, popping and preset check; then the 12-view benchmark | world | opus / high |
| 12 | Install Godot export templates (folder is empty; needs the owner's OK for the download), run `tools/dev.sh export`, check the library loads | UI | sonnet / low |
| 13 | Add `godot/assets/roads/SOURCES.md` (every asset folder needs one) | mechanics | haiku |
| 14 | Delete map tool debug scripts (`tools/mapbake` d*, t1-t4, tx, v*) after checking imports; run `validate.py` | research | haiku |
| 15 | One code review | any | sonnet / medium |
| 16 | Roadmap Next: zoning and lots, then buildings, vehicles, services | mechanics + UI | sonnet |
| 17 | Audio (none; on no roadmap). Ask the owner first | UI | sonnet |

## Stale docs (delegator)
* COVERAGE.md still shows autosave, lake work and default roads as active, and repeats road-rendering rows; ROADS.md "Left" lists camera framing, which is done.
* PROGRESS.md is a dead snapshot. BUGS.md and PLANNED_FEATURES.md are superseded by BACKLOG.md.
* `main` named in old instructions is `master` locally; legacy road work is on `master` and `sim_test/*` branches.

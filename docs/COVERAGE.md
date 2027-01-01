# Coverage board

Every aspect of the project has a state here: **active** (an agent has it), **queued** (who, and what starts it),
**later** (planned, not started) or **done** (checked). Goals are in [roadmap.md](../roadmap.md).

Delegator, whenever an agent reports: check its result, update this table, start whatever is now unblocked
(within the team limits in AGENT_GUIDE.md), and leave no row without an owner or a trigger.
On a new session, read this after HANDOVER.md.

Updated 2027-01-01.

**Scope (user, 2027-01-01):** the whole roadmap is not needed yet. Buildings, vehicles, economy and the like stay
"later"; the focus is the overhaul.

## Overhaul

| Aspect | State | Owner / trigger |
|---|---|---|
| Graphics pass 2: CRITIQUE.md 5-8 (clearcuts, forest variety, surf and shore, underwater), High preset (14.9 ms in handover/foliage.md), popping | done | eeb14f4, ccc677b (High 13.4 ms); popping not separately verified |
| Road bugs (BUGS_2027-01-01.md open items, earthworks review 1, 2, 4, 5) and planning sheet (docs/planning/) | done | 7032dc3, b235d51; new supports not checked by picture |
| Overlay view fixes (BUGS visual check 1-3: flat-ground topography, still-water arrows, shore markers) | done | 8ddfcc7 |
| Lake bugs: level depends on click point; undo at low fill (BUGS 5, 6) | done | 1d17b91 |
| Dark-green wedge under a raised road ramp (BUGS visual check 4, not confirmed) | queued | mechanics, after its current step |
| CRITIQUE.md 1, 3, 4 (elevated road, rural road context, road tint): blend wall dropped, Rural Road preset not done (ROADS.md) | queued | mechanics game-builder |
| CRITIQUE.md 9 (tiny grey text, statistics and overlay controls; check against handover/ui.md) | queued | UI agent |
| Canopy light: player-built junction and undo, dapples in movement and low sun, Low and High timing, TAA on High, cloud shadows | queued | graphics or foliage agent, after pass 2 |
| Ground clutter or sparsity close up; water as underground barrier, pooling in unconnected low ground (CRITIQUE.md user notes) | queued | world-builder (foliage, water) |
| Water follow-ups: surf motion, draining and large lakes unchecked in game; underwater view needs the camera tool; benchmark after last shader change | queued | water world-builder; camera tool |
| Editable scatter and ground-cover painter (proposal in handover/foliage.md) | queued | foliage opus with mechanics, after foliage renderer; UI module after |
| Missing SOURCES.md for road, water, vegetation assets | queued | owning agents; road and vegetation partly logged (6bc46e4, 125dac8) |
| Title screen cleanup, distinct from world creation and loading screens; topo map replaces satellite image | active | title-map and UI agents |
| Driver timeout crash: likely causes written up | active | ui-redesign agent; docs/CRASH_2027-01-01.md |
| Road tools: slope smoothing, roundabouts, TM:PE-like lane and junction rules | queued | mechanics builds, then UI agent adds the module |
| Junction markings: stop lines, crosswalks, turn arrows | active | junction-marks agent; user reports errors in junction_marks.rs; legacy code before the overhaul is a good reference for intersections |
| Legacy road aids: tangent curve handles, extension guides (9632938); Shift override, cubic ends, mid-road joins, crossing snaps untested | done | |
| Economy and demand v1 (money, road cost and upkeep, R/C/I demand), then zoning and lots data, junction control and lane rules | later | roadmap order; figures box in UI binds to economy |
| Water tool is more than lakes (user, 2027-01-01): players can hydroform a lot: draw and reroute rivers and creeks, ponds, canals, wetlands, dams, drain and fill, reshape shores; water follows the terrain. Includes the CRITIQUE.md user note on water as underground barrier and pooling | active | water-tool agent (rivers.rs, river_tool.gd, uncommitted) |
| Redo for road and terrain edits | done | b216a6f |
| UI: drag-resize cross-section, live road preview, favourites/recent, settings-page registry, edge lines, median, debug paths, close X | queued | UI agent |
| Terrain edits, roads, bulldozing update ground, trees, water; old saves open; overlays on new terrain | queued | game-builder, after editable scatter |
| Run-all tests on a quiet tree (tool_cost_test, layout_test failures noted), then export templates and export | queued | sonnet game-builder, after running agents finish |
| All 12 views: no holes or seams, 60 fps, GPU under 14 ms, no popping, no visible tiling | queued | world-builder, after pass 2 |
| Code review, one pass | queued | after the 12-view check |
| BUGS.md and PLANNED_FEATURES.md stale items (live ones are in BACKLOG.md) | queued | researcher |
| Usage and token audit (EFFICIENCY.md) | queued | haiku: after agent reports, past 20 minutes, or on a 6th agent |
| Camera (photo) tool with a realism graphics mode | done | tool in e764411; realism graphics mode not verified |
| Volumetric clouds experiment, optional with off switch | later | graphics sonnet |
| Vehicles, civilians, routing (research/vehicles_and_civs.md); unverified: Rocketbox in Godot, fake names vs trademarks | later | traffic step in roadmap.md |
| Buildings (research/buildings.md); straight-skeleton crate and bpypolyskel are GPL | later | zoning and buildings steps in roadmap.md |

## After the overhaul (roadmap.md, in order)

Connected map roads; intersections (sidewalk joints, markings); road types as ordered strips; zoning and lots;
buildings; vehicles and traffic; services and economy. Then: weather and seasons, night lighting, dynamic water,
forest brush and props, tunnels and interchanges, more maps, exported builds.
| Forest critique (user, 2027-01-01): default sky mostly sunny with scattered cloud; canopy light on roads and nearby objects; realistic bark brightness; cheap tree-to-ground blend; close-up quality within budget, effort where players look (edges, forest roads) | done | eeb14f4, ccc677b; not confirmed by the user |
| Underpasses (user, 2027-01-01): refused unless an arched tunnel is possible; for a bridged upper road, build the lower road first. Revisit when tunnels (terrain holes) exist | done | refusal in b235d51; tunnels later |
| Tunnels and arched underpasses (user, 2027-01-01): fake it, no voxels. Cut a hole in the terrain surface (mask discarded by the terrain shader; picking, vegetation and far LOD respect it), with a lined interior and portals so the underworld is never visible. Then underpasses are allowed instead of refused | queued | world-builder (hole) with game-builder (tunnel mesh, placement), after graphics pass 2 and road limits |
| UI redesign (user, 2027-01-01): slim vertical toolbar on the left, Cities: Skylines 2 inspiration, liquid-glass-inspired panels, less harsh and smaller; most things on the toolbar; remove the big population counter, small box for demand, money, population change | done | b216a6f, 36378ad; title screen cleanup is a separate row |

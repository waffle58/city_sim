# Coverage board

Every aspect of the project has a state here: **active** (an agent has it), **queued** (who, and what starts it),
**later** (planned, not started), **open** (not fixed or not confirmed) or **done** (checked). Goals are in [roadmap.md](../roadmap.md).

Delegator, whenever an agent reports: check its result, update this table, start whatever is now unblocked
(within the team limits in AGENT_GUIDE.md), and leave no row without an owner or a trigger.
On a new session, read this after HANDOVER.md.

Updated 2027-01-01 at session close, then First City wave 1-2 and wave 2 rows added (uncommitted); shipped build is the first beta (`0.05-26-Overhaul-Beta`). `backups/` is now `BACKUP/backups/`.

**Scope (user, 2027-01-01):** the whole roadmap is not needed yet. Buildings, vehicles, economy and the like stay
"later"; the focus is the overhaul.

## Next update: First City (0.06 to 0.09), 40 projects

Plan in [roadmap.md](../roadmap.md) and [planning/next_update_plan.md](planning/next_update_plan.md). Queued for the next session; playtest notes in [FEEDBACK_beta.md](FEEDBACK_beta.md).

### First City wave 1-2 and wave 2 (this session, uncommitted)

Status below is from the handover notes in `docs/handover/` and `docs/planning/`; a note saying "not run" or "open" means it is unverified.

| Aspect | State | Owner / trigger |
|---|---|---|
| A01 editor UI off screen: project window 1536x864 | open | by-eye check in the editor not done; screens under 1920x1080 or with scaling not covered |
| A02 wind and water flow views: cached arrows, per-frame budget | open | views_test passes; one 17.4 ms frame unexplained; layout_test not rerun |
| A14 sun beams and light on felled ground (live wood value) | open | beam strength in dense old wood; tree_test assertion; full dev.sh test not run |
| A15 weather panel, regional wind | open | water does not read weather (uniform `wind` clash); views_test and tools_test not rerun |
| M5 grassland and painted streets (map bake) | open | full bake not run; scatter.gd shore rule (drift agent); overview.png and cape_flattery*.webp stale |
| R1, R2 road deck height and crossing refusal | done per note | roadfix; tools_test rerun not done |
| R3 road undercuts (earthworks.rs) | done per note (roadfix 2) | two tests in roads/tests.rs; no run recorded |
| R4 road undo by position (road_tool.gd) | done per note (roadfix 3) | `_stacked_roads` in tools_test.gd; tools_test, elevation_test, highway_test not rerun since |
| Ramp grade fix (roadfix 3, limit_grade, too_steep_to_join) | done per note | accepted_ramps test un-ignored; no run recorded |
| Ramp wedge look under a raised road (road_structures.gd) | open | flat earth colour and closing wall not changed; check with elevation_test `elevation_side` |
| Save findings S4 (locked .bak blocks saves), S5 (no way back to .bak) | open | no owner; see [review_wave2.md](planning/review_wave2.md) items 1-2 |
| Save recovery fixes | active | savefix2 agent; no result note yet; review_wave2.md items 1-7 |
| Full test run | to come | wave-end full run not yet run |
| W1 water prototype (lake basin, white streak on trench) | done, PASS WITH CONDITIONS | stand-in judge, not the owner's check ([w1/verdict.md](planning/w1/verdict.md)); conditions apply to W3 |
| W2 dry unless reached (sea mask, dry pits) | open, not finished | sea_test FAILS: trench does not flood pit; bridge cargo tests, lake_test, river_test, benchmark not rerun ([handover/w2.md](handover/w2.md)) |
| W2 trench (water front, flooding) | open | bed stays at 504.5 beside a map road; find cause or give `_coast_spot()` a road-free shore |
| Seafloor depth (map bake, `seafloor.py`) | done | full bake not run; existing saves keep the old map; ships need 350 m clearance |
| A06 split of roads.rs, terrain.rs, sim.rs | done | parts 1 and 2 ([handover/a06.md](handover/a06.md)) |
| A07 one id rule | done | A08 next: swap_remove and the one `.position(` left in remove_member ([handover/a07.md](handover/a07.md)) |
| C5 city comforts (rename, Save as, Continue, Recentre) | done | key rebinding and minimap skipped on purpose |
| M2 highways part 1 and exits (designation, edge continuation) | done | Hoko Ozette Road and SR 112 exits at 2+2; new cities only ([handover/m2.md](handover/m2.md)) |
| M2 edge scenery (lane paint on scenery part, exit marker, side roads under divided road) | open | m2.md next 1-2; plain asphalt stops at the edge |
| Hoko link (Hoko Ozette Road to SR 112 inside the city) | deferred | about 80 routes tried, none fit; revisit once map roads can bridge gullies ([decisions_log](planning/decisions_log.md)) |
| M3 highways (median, carriageways, dead ends, markings) | later | needs M2 part 2 done; divided road is a plain slab until then |
| Plains ground (grass plains: ground grain, tufts end, field band, tiling) | open | clutter and tufts done ([handover/plains.md](handover/plains.md)); critique 3.2-3.4 not done; `terrain.gdshader` still has its own cover copy |
| Forest seam (single trees to far skin, step 2) | open | tone closer, not equal; alder dots, skin contrast, clearing edges, horizon strip open; movement, overcast, Low/High unchecked ([handover/foliage.md](handover/foliage.md)) |
| Morning sea (8 h, pale milky blue) | open | 10 h a little pale; morning mist in sky.gd; critique 2.1-2.4 ([critique_wave2.md](planning/critique_wave2.md)) |
| A05 cleanup | open | approved; delete checks not run; BUGS.md, PLANNED_FEATURES.md, ROAD_EDITING_DESIGN.md still tracked |

## Overhaul

| Aspect | State | Owner / trigger |
|---|---|---|
| Tree tool: single placement, brush, weighted species mix, right-click removes natural or planted trees, undo, save 26 | done | ba3f094, 4e787c9 |
| Rivers, creeks and canals tool (dig and reroute; lakes and rivers cannot be edited after placing) | done | 1de61f3; editing after placing open |
| Water tool, rest: ponds, dams, wetlands, shore reshaping, drain and fill, water underground or pooling in low ground; steep rivers look solid white and banks can show a hard foam edge | queued | water world-builder; CRITIQUE.md user notes |
| Canopy light: player-built junction and undo, dapples in movement and low sun, Low and High timing, TAA on High, cloud shadows | queued | graphics or foliage agent |
| Ground clutter or sparsity close up | queued | world-builder (foliage) |
| Water follow-ups: surf motion, draining and large lakes unchecked in game; underwater view needs the camera tool; benchmark after last shader change | queued | water world-builder; camera tool |
| Ground-cover painter and editable scatter (proposal in handover/foliage.md); tree tool is done | queued | foliage opus with mechanics; UI module after |
| Missing SOURCES.md for road, water, vegetation assets | queued | owning agents; road and vegetation partly logged (6bc46e4, 125dac8) |
| Title, new city, load and settings screens; topo title map replaces the satellite image | done | a5d3e56, cb57a3f |
| Driver timeout crash: likely causes written up; not confirmed fixed | open | no agent; docs/CRASH_2027-01-01.md |
| Road tools: slope smoothing, roundabouts, TM:PE-like lane and junction rules | queued | mechanics builds, then UI agent adds the module |
| Junction markings: stop lines, crosswalks, turn arrows; right-hand traffic and lane direction fix | done | 8ff0306, 651c70f |
| Dark-green wedge under a raised road ramp (BUGS visual check 4, not confirmed) | queued | mechanics, after its current step |
| CRITIQUE.md 1, 3, 4 (elevated road, rural road context, road tint): blend wall dropped, Rural Road preset not done (ROADS.md) | queued | mechanics game-builder |
| CRITIQUE.md 9 (tiny grey text, statistics and overlay controls): captions enlarged, UI fits smaller windows | done | ba3f094, 4e787c9; check against handover/ui.md |
| Legacy road aids: tangent curve handles, extension guides (9632938); Shift override, cubic ends, mid-road joins, crossing snaps untested | done | |
| Overlay view fixes (BUGS visual check 1-3) | done | 8ddfcc7 |
| Lake bugs: level depends on click point; undo at low fill (BUGS 5, 6) | done | 1d17b91 |
| Road bugs (BUGS_2027-01-01.md open items, earthworks review 1, 2, 4, 5) and planning sheet (docs/planning/) | done | 7032dc3, b235d51; new supports not checked by picture |
| Road cost fix | done | beta |
| Redo for road and terrain edits | done | b216a6f |
| Camera (photo) tool with a realism graphics mode | done | tool in e764411; realism graphics mode not verified |
| Graphics pass 2 (CRITIQUE.md 5-8), High preset 13.4 ms; popping not judged by eye | done | eeb14f4, ccc677b |
| Forest critique (user, 2027-01-01): scattered cloud default, canopy light, bark, cheap tree-to-ground blend | done | eeb14f4, ccc677b; not confirmed by the user |
| Underpasses (user, 2027-01-01): refused unless an arched tunnel is possible; for a bridged upper road, build the lower road first | done | refusal in b235d51; tunnels later |
| Tunnels and arched underpasses: fake it, no voxels. Cut a hole in the terrain surface (mask discarded by the terrain shader; picking, vegetation and far LOD respect it), lined interior and portals. Then underpasses are allowed | queued | world-builder (hole) with game-builder (tunnel mesh, placement) |
| UI redesign (user, 2027-01-01): slim vertical toolbar on the left, Cities: Skylines 2 inspiration, liquid-glass-inspired panels, smaller and less harsh; most things on the toolbar; small box for demand, money, population change | done | b216a6f, 36378ad |
| UI: drag-resize cross-section, live road preview, favourites/recent, settings-page registry, edge lines, median, debug paths, close X | queued | UI agent |
| Exit: "Exit to menu" asks first when there are unsaved changes; close-window prompt; autosave every 5 minutes; interrupted-save recovery; load errors shown; refusal reasons | done | 4e787c9 |
| Undo and redo in Select; PgUp tilt; bulldoze junctions, lakes and rivers; ground cover felled with trees | done | 4e787c9 |
| Terrain edits, roads, bulldozing update ground, trees, water; old saves open; overlays on new terrain | queued | game-builder; old saves and asymmetric or one-way roads (traffic fix) untested |
| Run-all tests: `tools/dev.sh test` passes in full | done | beta |
| Release export: `target/export/CitySim.exe`, ship whole folder (about 790 MB); templates in target/export_templates | done | 4e787c9 |
| Beta checks (user to confirm in a normal window): exe and dev run showed 33 fps about 4 s after a new city, off-screen, unexplained; editor's embedded Game view not tried; 300 m brush frame time not measured; planted trees not drawn past about 2.6 km; load-error screen, refusal messages, PgUp fix and .tmp recovery untested | queued | user, then game-builder or world-builder |
| Views on High, RX 580, 1080p: no holes or seams seen; 73-205 fps, forest floor slowest; fly-through 120 fps average, p99 24.3 ms, worst 31.5 ms | done | beta; full 12-view set not rerun since |
| Beta known gaps: no sound; no city rename or save as; no minimap or recentre; no key rebinding; saving runs on the main thread | later | user to prioritise |
| Code review, one pass | queued | reviewer, wave A of 0.06 |
| BUGS.md and PLANNED_FEATURES.md stale items (live ones are in docs/BACKLOG.md) | queued | researcher |
| Usage and token audit (EFFICIENCY.md) | queued | haiku: after agent reports, past 20 minutes, or on a 6th agent |
| Volumetric clouds experiment, optional with off switch | later | graphics sonnet |
| Vehicles, civilians, routing (docs/research/vehicles_and_civs.md); unverified: Rocketbox in Godot, fake names vs trademarks | later | traffic step in roadmap.md |
| Buildings (docs/research/buildings.md); straight-skeleton crate and bpypolyskel are GPL | later | zoning and buildings steps in roadmap.md |
| Economy and demand v1 (money, road cost and upkeep, R/C/I demand), then zoning and lots data, junction control and lane rules | later | roadmap order; figures box in UI binds to economy |

## After the overhaul (roadmap.md, in order)

Connected map roads; intersections (sidewalk joints, markings); road types as ordered strips; zoning and lots;
buildings; vehicles and traffic; services and economy. Then: weather and seasons, night lighting, dynamic water,
forest brush and props, tunnels and interchanges, more maps, exported builds.

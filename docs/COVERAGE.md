# Coverage board

Every aspect of the project has a state here: **active** (an agent has it), **queued** (who, and what starts it),
**later** (planned, not started) or **done** (checked). Goals are in [roadmap.md](../roadmap.md).

Delegator, whenever an agent reports: check its result, update this table, start whatever is now unblocked
(within the team limits in AGENT_GUIDE.md), and leave no row without an owner or a trigger.
On a new session, read this after HANDOVER.md.

Updated 2027-01-01.

## Overhaul

| Aspect | State | Owner / trigger |
|---|---|---|
| Terrain, sky | done (agent's tests); open in HANDOVER.md: canopy tier 3 (with foliage); clouds, night sky, dark forest interiors, TAA (graphics step) | foliage opus / graphics sonnet |
| Editable scatter and ground-cover painter (ARCHITECTURE.md "Editable vegetation and scatter") | queued | foliage opus with mechanics game-builder, after foliage renderer; UI module after |
| forest_ground over budget (16.3 ms GPU total) | queued | foliage opus |
| Missing SOURCES.md for road, water, vegetation assets | queued | foliage agents for vegetation; water and road steps for theirs |
| Sea, lakes, rivers | first pass done; open: cliff foam, sheltered bays, lake reflections, motion check; river gravel tiling and dark wet sand sent to terrain | world-builder 2, on standby |
| Menus, panels, road type editor, settings | first step done (agent reports tests pass; menu_test failed once, flaky) | game-builder (UI), on standby |
| CRITIQUE.md items 4-5 (statistics strip, overlay button, tiny grey text) | done (agent's layout_test) | UI agent, on standby |
| Contour overlay may paint broad stripes on level ground (seen on test world only) | queued | check on real terrain with the overlays step |
| CRITIQUE.md items 1-3 (rural sidewalks, worn pavement, shoulders and ditches) | queued | road rendering step, after terrain |
| UI remaining: overlay and settings-page registries, redo, drag-resize cross-section, live road preview, favourites/recent, edge lines, median | queued | UI agent, after critique; redo and new road data with mechanics |
| Road, select, bulldoze, terrain tools; citizens; save/load | standby, more work later | game-builder (mechanics): called by the user, delegator or UI agent; for fine-tuning, new research, or new tools once terrain allows |
| No visible tiling (large seamless textures, stochastic sampling, breakup) and an accurate, artifact-free heightmap; hand shaping pushed to the template allowed | active, checked again at the 12-view pass | world-builders; applies to every ground and water surface |
| CRITIQUE.md water items: flat beach with few foam lines, no gravel bars or islands on rivers and lakes | queued | water world-builder, after terrain lands (terrain items sent to terrain agent) |
| Forests look flat and dull: normal mapping, light through leaves and light rays, depth at distance | queued, not urgent | graphics sonnet's next step (leaf shaders only once foliage opus is done with them) |
| Cheap water eyecandy: underwater look when the camera dips below, parallax, caustics if needed; cheap god rays | queued | graphics sonnet's next step (water files are free, water agent on standby) |
| Experiment: cheap dynamic volumetric clouds, as an optional add-on with an off switch | later | graphics sonnet, after the basic cloud layer is measured |
| Day/night, clouds, moon and stars, mist, weather setting, street lamps | first pass done (agent's report); lamps untested with roads; interiors and cloud shadows sent to foliage opus | graphics sonnet, on standby |
| Default real roads in new games (highways and vital state routes only, real profiles), road rendering, CRITIQUE items 1-3 | active | mechanics game-builder (called back 2027-01-01) |
| Default starting area: highway exit, dead end, flattened cleared patch; terrain tools verified on new terrain | active | mechanics game-builder |
| Player-made lakes (create, remove, save) | active | water world-builder with mechanics |
| Out-of-place bright green branch texture on forest floor | active | foliage opus |
| Bridges, elevated roads on foundations, tunnels, no terrain clipping | queued | mechanics, after default roads and start area; world-builder if tunnels need terrain holes |
| Road tools: slope smoothing, roundabouts, TM:PE-like lane and junction rules | queued | mechanics builds, then UI agent adds the toolbar module |
| Water flow data for dams and sewage | active | water world-builder |
| Gentle directional wind shared by foliage, clouds, water | active | foliage opus |
| Views toolbar of its own: topography, slope, debug paths, wind direction, water flow (later traffic, utilities); each view a registered module | backburner | UI agent, once wind and water-flow data exist |
| Live items from old bug and feature lists | done: docs/BACKLOG.md (researcher) | give items to the owning agent when it is next on those files |
| AUDIT.md gaps: autosave, quit prompt, clock saved, run-all tests, export preset | active | sonnet game-builder |
| AUDIT.md other gaps (start-area camera, lake UI and bridge, stale rows) | queued | relay to owning agents as they report |
| Active now: foliage (opus) and graphics (sonnet) | active | replaces the "queued" and "sonnet now" notes in the two rows below |
| Graphical fidelity: day/night cycle, shadows, lights (incl. night), map rendering ("mapping"), eyecandy, all within frame budget | queued | the foliage sonnet, when opus takes foliage over; earlier only if needed and affordable (delegator decides) |
| Forest, grass, plants, scatter (rocks, logs, driftwood) | active (docs/FOLIAGE.md) | sonnet game-builder now; an opus world-builder takes over when one is free, then sonnet stops |
| Road rendering: player roads, map roads, bridges | queued | mechanics game-builder, called when terrain passes (renderer exists, unchecked) |
| Map data validator (`tools/mapbake/validate.py`) | queued | same game-builder, same step |
| Terrain edits, roads and bulldozing update ground, trees, water; undo; old saves open | queued | game-builder after forest and water land |
| Overlays on the new terrain | queued | with the step above |
| All 12 views: no holes or seams, 60 fps, GPU under 14 ms, no popping | queued | world-builder after forest |
| Code review, one pass | queued | after the 12-view check |
| BUGS.md and PLANNED_FEATURES.md predate the overhaul: drop stale items, keep live ones | queued | researcher after UI and mechanics report |
| Agent token audit (docs/EFFICIENCY.md) | active, then repeated | researcher (haiku) after each batch of agent reports |
| Light through the canopy (user, 2027-01-01). Priority: ground, bark and forest interior lit as if through a tree (dappled sun, leaf transmission, scattered bounce). Lesser: god rays leaking through branches. Branches are mostly flat planes, so faking is fine | queued | next foliage or graphics world-builder, once the running foliage and water steps report; same budget |
| Camera (photo) tool with a graphics mode for realism that would be unplayable in game: darker nights and similar | queued | graphics agent (look) with UI agent (tool and panel), cooperatively; after canopy light |
| Water follow-ups: settings toggle for `Quality.god_rays`; underwater view unreachable (camera stays 3 m above water), wants the camera tool; surf motion unchecked | queued | UI agent after its current step; camera tool |
| Bug (user, 2027-01-01): contour and topography overlays react to grass and trees; should follow terrain only | active | UI agent |
| Bug (user, 2027-01-01): grass and plants stick out of roads | active | graphics agent |
| Roads (user, 2027-01-01): road creation must prevent terrain clipping; no clipping on default roads; highways and default spawned roads connect to the map edge; if the area lacks large infrastructure, one or two fake but realistic highways are allowed | queued | game-builder (mechanics), sonnet medium, when the road look step reports |
| Planning map (user): drawable topo sheet in docs/planning/ for agreeing roads and start area; marks read back to game x/z | active | sonnet low |
| Road bugs from docs/BUGS_2027-01-01.md (ground road under a raised road splits the deck; grade view ignores decks) | queued | game-builder (mechanics), after the clipping step |
| Redo for road edits; terrain redo | queued | game-builder (mechanics), next step after road rendering |
| Vehicles, civilians, routing (research/vehicles_and_civs.md): own parametric vehicle generator (Kenney only as placeholder); civilians Microsoft Rocketbox (MIT) with vertex animation; own lane graph with IDM and MOBIL | later | traffic step in roadmap.md; unverified: Rocketbox in Godot, fake names vs trademarks |
| Buildings (research/buildings.md): own Rust generator, presets stored like RoadProfile, CC0 textures, HABS/HAER for real buildings; straight-skeleton crate and bpypolyskel are GPL | later | zoning and buildings steps in roadmap.md |
| Reference research | later | researcher, only when an agent needs an answer |

## After the overhaul (roadmap.md, in order)

Connected map roads; intersections (sidewalk joints, markings); road types as ordered strips; zoning and lots;
buildings; vehicles and traffic; services and economy. Then: weather and seasons, night lighting, dynamic water,
forest brush and props, tunnels and interchanges, more maps, exported builds.

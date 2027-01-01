# Paused 2026-12-31 (usage limit)

All agents stopped mid-task on request. Files on disk may be half-written: check before building on them.

| Run | What | Resume |
|---|---|---|
| wf_ebe2052a-9f9 | map data, Rust render services, tree/ground assets, app shell/tools/UI (all unfinished) | script overhaul-foundation-wf_ebe2052a-9f9.js |
| wf_20056041-607 | research/nature, streets_and_buildings, cities_skylines, other_games (all unfinished) | script reference-library-wf_20056041-607.js |

Scripts are in ~/.claude/projects/c--Projects-city-sim/c6444481-.../workflows/scripts/.
Workflow resume works only in the same session. In a new session, do NOT rerun the scripts from scratch:
give each unfinished job to one agent with "finish what is on disk".

## Next (terrain first; replaces resuming the workflows)
Start a new session with `/model sonnet` and `/effort low`: it delegates (AGENT_GUIDE.md, Team).
Goal: the new terrain visible in game, then water. Do not resume either workflow.
1. Main session (sonnet): build, then list only what is broken or missing on the path map data -> bridge render API -> terrain. No wider audit.
2. One `world-builder`: fix that path AND build the terrain clipmap (ARCHITECTURE.md). Screenshot and benchmark 2 views only.
3. Only if terrain passes: a second `world-builder` for water (sea, lakes, rivers).
4. One `game-builder` only for breakage that stops the game being driven.

One `researcher` (haiku, low) only when terrain or water work needs an answer `research/` lacks.

Queued (2027-01-01): vegetation renderer (`godot/world/vegetation/`, tiers in ARCHITECTURE.md) by one fresh
`world-builder` as soon as terrain passes. Assets and Rust tree placement are already on disk.

Deferred until terrain and water work: bulk research and pictures, UI polish, road type editor, forest, new assets,
full 12-view benchmark, code review (one pass over terrain and water together, afterwards).

## Terrain: done 2027-01-01
Works: clipmap, culled grid, 12 ground materials with stochastic tiling, sun/sky/haze by hour. No cracks; 2.5-3.0 ms at 1080p.
The map's heights match the lidar source (median error 0.01 m on land), so the template was not reshaped. Lidar cliffs at the cape are 50-70 degrees, not vertical.
For water: include `terrain_clipmap.gdshaderinc`, call `terrain_height(xz)`; river beds come from control G, wet sand from height above the sea.
Open:
* Tier 3 canopy (ground raised by stand height, canopy texture) beyond the impostors: far hills look bare. Belongs with foliage; raise only in `terrain.gdshader`, and widen the bounds in `nodes.rs`.
* Sky done: day/night, weather setting, night sky, mist, node street lamps (not yet seen with roads). Open: sun shafts, cloud shadows on ground.
* TAA (High preset): node order changes between frames, so motion vectors of the ground can be wrong. Not checked.

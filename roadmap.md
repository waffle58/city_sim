# City Sim roadmap

Rewritten 2026-12-31 for the overhaul. The previous roadmap, with its detailed road and terrain notes, is in
`backups/2026-12-31_pre_overhaul/docs/roadmap.md`. Technical contract: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Numbers to hit: [docs/VISUAL_TARGETS.md](docs/VISUAL_TARGETS.md).

**Goal:** a city builder that looks real at a glance, holds up when you zoom in, and runs at 60 fps at 1080p on an RX 580.

A milestone is finished when its "done when" line is true on the baseline machine, shown by a benchmark run and by looking at the captures.

## Now: the overhaul

| # | Milestone | Done when | State |
|---|---|---|---|
| 1 | Foundation: map bake, Rust render services, tree and ground assets, app and tools | The map validator passes, every `WorldRender` call returns real data, each tool has a passing scripted test | In progress |
| 1b | UI to spec: [docs/UI_DESIGN.md](docs/UI_DESIGN.md), full road type editor restored | Every tool, road type field, overlay and statistic is reachable by mouse alone; a feature can be added or removed in one line | Next |
| 2 | World renderers: terrain, water, forest, sky, map roads | All 12 benchmark views render with no holes, seams or floating objects | Next |
| 3 | Look and speed | Every view is at 60 fps or better with GPU time at or under 14 ms; the slow camera move shows no popping; captures hold up beside reference photos and Cities: Skylines shots | |
| 4 | Editing on the new world | Terrain edits, roads and bulldozing update ground, trees and water in step; undo restores them; old saves open | |

## Next: make it a city

Ordered by what unlocks the most.

1. **Connected map roads.** Turn the region's highways and main roads into real, editable roads, so a new city starts from an outside connection. Today they are scenery.
2. **Intersections.** Finish junction shapes, lane markings, crossings and stop lines. Roads are what players look at most.
3. **Road types as ordered strips.** Drive, bus, bike, parking, tram, median, planting and sidewalk in any order, each side on its own, shareable as a small file. This is where we go past other city builders.
4. **Zoning and lots.** Lots along road edges, with slope and water limits shown through the slope overlay.
5. **Buildings.** One small coastal town set first (houses, shops, harbour sheds), with the same detail-level rules as trees. Nothing ships without a far version. Presets saved like road profiles, editable by the player ([research](docs/research/buildings.md)).
6. **Vehicles and traffic.** Lane following, then junction rules, then queues. Draw cost is budgeted before the first car is added. Debranded analogs, one matching model pipeline for vehicles and civilians ([research](docs/research/vehicles_and_civs.md)).
7. **Services and economy.** Power, water, jobs and money, each with its own map overlay.

## Later

- Rain, wet surfaces, low cloud and fog banks; seasons
- Night lighting
- Water that responds to digging and damming
- Forest brush and hand-placed trees, rocks and props
- Tunnels, elevated roads and interchanges
- More maps baked with the same pipeline
- Exported builds (the library path still points into `target/`)

## Rules that keep it fast

- Every new kind of object arrives with its far version and a place in the frame budget.
- Measure on the baseline machine before and after. Keep both runs in `captures/`.
- Nothing heavy on the main thread; stream it and cap the uploads per frame.
- One ground height function. If two systems disagree about the ground, that is a bug.
- Detail changes fade; they never switch.

## Known gaps

Small defects live in [BUGS.md](BUGS.md). Larger known gaps:

- Trees cannot be edited by hand, apart from what roads and bulldozing clear.
- Water is shaped when the map is baked. Digging next to a river will not redirect it.
- Citizens are still simple markers, and population events are off by default.

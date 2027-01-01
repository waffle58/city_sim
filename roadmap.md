# City Sim roadmap

Rewritten 2026-12-31 for the overhaul, updated 2027-01-01 after its beta. The previous roadmap, with its detailed road and terrain notes, is in
`backups/2026-12-31_pre_overhaul/docs/roadmap.md`. Technical contract: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Numbers to hit: [docs/VISUAL_TARGETS.md](docs/VISUAL_TARGETS.md).

**Goal:** a city builder that looks real at a glance, holds up when you zoom in, and runs at 60 fps at 1080p on an RX 580.

A milestone is finished when its "done when" line is true on the baseline machine, shown by a benchmark run and by looking at the captures.

## Now: 0.06, Roads and Water (draft, not yet confirmed by the user)

The overhaul shipped as `0.05-26-Overhaul-Beta` ([UPDATES.md](UPDATES.md)). This update makes that beta solid, then
finishes shaping the land and building roads on it. Buildings, vehicles and the economy stay out, so that they start
on a base that holds. Release name: `0.06-<save version>-RoadsAndWater-Beta`.

| # | Milestone | Done when |
|---|---|---|
| 0 | **Playtest fixes.** The user's beta oddities, the unverified beta checks (33 fps after a new city, fly-through hitches, editor Game view, refusal and load-error screens), one code review, and a one-Godot-at-a-time lock in `tools/dev.sh` | Every listed oddity is fixed or explained, review findings are closed, frame rate in a normal window is understood |
| 1 | **Water that behaves.** No water underground or pooling in unconnected low ground; select and edit lakes and rivers; ponds, dams, drain and fill, shores; steep rivers and bank foam look right; roads see water drawn before or after them | Dig, dam, drain and reroute work by mouse, survive save and load, and undo |
| 2 | **Roads and junctions.** Connected, editable map roads with outside connections; junction shapes and lane rules; roundabouts; slope smoothing; Rural Road preset; cross-section drag and live preview | A new city starts on editable roads that reach the map edge, and any two road types join cleanly |
| 3 | **Tunnels and arched underpasses.** Cut a hole in the terrain surface (no voxels), lined interior and portals | A road passes under a hill or another road with no view of the underworld |
| 4 | **Comforts.** City rename and save as, recentre and go-to, key rebinding, saving off the main thread, ground-cover painter | All reachable by mouse, with tests |
| 5 | **Release.** Full test run, 12-view check, frame time, export, update log, handover | `tools/dev.sh test` passes, every view holds 60 fps on the RX 580, the exe runs a city |

Open choices for the user: **sound** (none today; ambience and UI clicks could join milestone 4), and whether road types
as ordered strips (item 3 below) belongs in this update.

### How it is delegated

The main session only delegates, checks, commits and pushes. Team limits: 4 agents is ideal, 5 the most.

| Wave | Work | Agent, model / effort | Starts when |
|---|---|---|---|
| A | Turn the oddities into a bug list with repro and owner | triage, haiku / high | the user lists them |
| A | `tools/dev.sh` Godot lock | chore, haiku / high | at once; before any parallel Godot work |
| A | Code review of `main..overhaul`, roads and saves first | reviewer, opus | at once |
| A | Oddity and review fixes, one batch per area | 1-2 builders, opus | triage done |
| B | Water level and underground pooling, then ponds, dams, shores | world-builder, opus | wave A fixes in |
| B | Lake and river select and edit, water panel | game-builder, opus | water level model settled |
| B | Connected map roads, then junction shapes and lane rules | mechanics, opus | wave A fixes in |
| B | Rural preset, cross-section drag, live preview | UI, sonnet / medium | with mechanics |
| C | Tunnel hole in terrain, then tunnel mesh and placement | world-builder and game-builder, opus | junction work done |
| C | Comforts, one step per agent | game-builder, sonnet / medium | any free slot |
| Release | Checks and export, then records | builder, opus; clerk, haiku / high | all milestones met |

Rules for every wave:

* One step per agent; hand back near 100k context, audit at 20 minutes, never resume a finished heavy agent.
* Files that two agents need (`sim.rs`, `save.rs`, `terrain.rs`, `game_ui.gd`) have one owner at a time.
* Only the delegator commits. A save-version bump is claimed by one agent at a time.
* Each wave ends with the full test run, a commit and a push.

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
- Hand-placed rocks and props
- Interchanges
- More maps baked with the same pipeline
- Installer and signed builds

## Rules that keep it fast

- Every new kind of object arrives with its far version and a place in the frame budget.
- Measure on the baseline machine before and after. Keep both runs in `captures/`.
- Nothing heavy on the main thread; stream it and cap the uploads per frame.
- One ground height function. If two systems disagree about the ground, that is a bug.
- Detail changes fade; they never switch.

## Known gaps

Open defects and unverified checks live in [docs/COVERAGE.md](docs/COVERAGE.md); older debt in [docs/BACKLOG.md](docs/BACKLOG.md).

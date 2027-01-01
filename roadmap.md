# City Sim roadmap

Rewritten 2026-12-31 for the overhaul, updated 2027-01-01 after its beta. The previous roadmap, with its detailed road and terrain notes, is in
`backups/2026-12-31_pre_overhaul/docs/roadmap.md`. Technical contract: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Numbers to hit: [docs/VISUAL_TARGETS.md](docs/VISUAL_TARGETS.md).

**Goal:** a city builder that looks real at a glance, holds up when you zoom in, and runs at 60 fps at 1080p on an RX 580.

A milestone is finished when its "done when" line is true on the baseline machine, shown by a benchmark run and by looking at the captures.

## Now: 0.06, Roads and Water (proposed; owner decisions open)

The overhaul shipped as `0.05-26-Overhaul-Beta` ([UPDATES.md](UPDATES.md)). This update fixes what the
[beta playtest](docs/FEEDBACK_beta.md) found, then brings water up to the bar of other city builders, then roads.
Sound, buildings, vehicles and the economy stay out. Release name: `0.06-<save version>-RoadsAndWater-Beta`.
Per step files, agents, repros and checks: [docs/planning/0.06_plan.md](docs/planning/0.06_plan.md).

Milestones in order of owner impact. **Must** blocks the release.

### 1. The beta works (must)
- [ ] In the editor's Game view and in a window, every menu and panel is on screen.
- [ ] The Wind view shows arrows; the water views pan with no frame over 16.7 ms.
- [ ] Frame rate after a new city is 60 fps in a normal window, or the reason is written down and accepted.
- [ ] Code review findings are closed.

### 2. Water that behaves like a city builder's (must)
- [ ] A pit dug inland stays dry until a trench joins it to water.
- [ ] A lake or drawn river can be selected, its level, course, width and depth changed, and removed, by mouse, with preview and undo.
- [ ] Water visibly rises, drains and spills after a change instead of jumping.
- [ ] Roads cannot be laid through a river unnoticed; steep rivers and banks no longer show solid white or hard foam.
- [ ] Dams and one-click ponds work and survive save and load (should).

### 3. Roads
- [ ] Rural Road is a preset in every city, any two presets join cleanly, and outside connections are marked (must).
- [ ] A node can be turned into a sized roundabout (should).
- [ ] A run of road can be smoothed to a grade limit (should).

### 4. Tunnels and comforts
- [ ] City rename, save as and recentre (should).
- [ ] A road passes under a hill with no view into the underworld (should; may move to 0.07).
- Cut first: key rebinding, ground-cover painter, background saving, wind speed field, shore brush, wetlands, grid and parallel roads.

### Release (must)
- [ ] `tools/dev.sh test` passes, every view holds 60 fps at 1080p on the RX 580, the exe and the editor both run a city, records updated.

### Sessions and delegation

| Session | Wave | Work | Agents |
|---|---|---|---|
| 1 | 1 | Editor view; overlays; frame rate; code review | 4: sonnet, opus x3 |
| 1 | 2 | Dry low ground; lake editing; rural preset and roads seeing rivers | 3 opus, haiku for chores |
| 2 | 3 | River editing; water response and looks; roundabouts | 3 opus |
| 2 | 4 | Dams and ponds; slope smoothing; save as and recentre | 3: opus x2, sonnet |
| 3 | 5 | Tunnels (if kept), release, records | opus, haiku |

The main session only delegates, checks, commits and pushes. 4 agents is ideal, 5 the most; one step per agent, handed back
near 100k context. One Godot GPU run at a time; one owner at a time for `sim.rs`, `save.rs`, `terrain.rs`, `game_ui.gd`;
one save-version claimer at a time. Each wave ends with the full test run, a commit and a push.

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

# City Sim roadmap

Rewritten 2026-12-31 for the overhaul, updated 2027-01-01 after its beta and the playtest answers. The previous roadmap, with its detailed road and terrain notes, is in
`backups/2026-12-31_pre_overhaul/docs/roadmap.md`. Technical contract: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Numbers to hit: [docs/VISUAL_TARGETS.md](docs/VISUAL_TARGETS.md).

**Goal:** a city builder that looks real at a glance, holds up when you zoom in, and runs at 60 fps at 1080p on an RX 580.

A milestone is finished when its "done when" line is true on the baseline machine, shown by a benchmark run and by looking at the captures.

## Now: First City (0.06 to 0.09), one large update, 43 projects

The overhaul shipped as `0.05-26-Overhaul-Beta` ([UPDATES.md](UPDATES.md)), about 40 projects. This update is that size plus
three added for the light bug and the weather tool, bundled into one session: **A** repair the foundation, **W** water, **M** map, **B** finish the trunk (basic city mechanics,
slowly, on legacy code), **C** branches and leaves. Sound stays out. Per project scope, files, agents and checks:
[docs/planning/next_update_plan.md](docs/planning/next_update_plan.md). Architecture choices, with decision matrices:
[docs/planning/architecture_decisions.md](docs/planning/architecture_decisions.md). Owner decisions are listed below.

Release tags and save versions: `0.06-27-Foundation`, `0.07-29-LandAndWater`, `0.08-30-Trunk`, release `0.09-31-FirstCity-Beta`
(save 27 ids and shards, 28 props and connections, 29 water sources and levels, 30 city, 31 tunnels and services). Saves from
earlier versions need not load.

### Milestones: done when

**1. Foundation and light (A01-A16; must, A16 should)**
- [ ] Loading from the editor and in a window, every menu and panel is on screen; `Play.cmd` opens the game.
- [ ] Wind view shows arrows; water views pan with no frame over 16.7 ms; 60 fps after a new city, or the reason accepted.
- [ ] Temporary and scrap code and files are gone, backups verified first; big source files split; tests pass.
- [ ] Ids, households, tick systems, compact columnar id-range shards, routes and inspector work; a 100k-person run is written down.
- [ ] No sun bleed on open or felled ground; beams come from the sun through trees that are really there.
- [ ] A dev panel sets time of day, clouds and regional wind; ground and foliage follow time and weather.

**2. Land and water (W1-W7, M1-M6)**
- [ ] The owner has judged the dam and trench prototype.
- [ ] Inland pits stay dry until a trench joins them; no water under ground or floating edges; map rivers react to digging.
- [ ] Lakes and rivers are edited by handle with undo; water rises, drains and spills; no spring object or water structure.
- [ ] Water gathers from natural landforms (should); a raised level floods predictably, and the flood shape is shown first.
- [ ] New cities start on the handcrafted pad off the forest highway; the beach road is unchanged.
- [ ] More two-lane highways, one or two divided highways with grass medians; exits run past the playable edge without a
      bottleneck.
- [ ] More natural grassland; the prop and grass brush works.

**3. Trunk (B1-B8)**
- [ ] Zoned lots grow buildings; households arrive by highway, hold jobs, work shifts, make need and leisure trips on a shared
      clock and age. Children and roommates come later.
- [ ] Money and demand are real numbers with reasons (must). Cars and junction control (should).

**4. Branches and release (C1-C6)**
- [ ] First-minutes guide, utilities, roundabouts, slope smoothing, comforts (should); tunnels (cut first).
- [ ] `tools/dev.sh test` passes, every view holds 60 fps at 1080p on the RX 580, exe and editor run.

### Waves

Each wave ends with full tests, commit, push. 4 agents ideal, 5 most. Opus unless noted. One GPU run at a time; one owner
of `sim.rs`, `save.rs`, `terrain.rs`, `game_ui.gd`.

| Wave | Projects (parallel) | Owned files | Rough use, M tokens |
|---|---|---|---|
| 1 | A01, A02, A04, A05 (haiku), W1 | none | 10 |
| 2 | A06, A03, M5, A14 | A06: sim, roads, terrain, game_ui | 13 |
| 3 | A07, W2, M2, M4 | A07: sim; W2: terrain | 14 |
| 4 | A08, M3, W3, M1, A15 | A08: sim; M1: terrain | 19 |
| 5 | A10, A09, W4, A12 | A10: save; A09: sim | 14 |
| 6 | A11, M6, W5, A16 | A11: sim; M6: save, game_ui | 20 |
| 7 | A13 (haiku), W6, C5 (sonnet), C3 | W6: save, terrain; C5: game_ui | 13 |
| 8 | B1, W7 | B1: save | 8 |
| 9 | B2, B3, C4 | B3: sim; C4: terrain, save | 13 |
| 10 | B4, B6, C2 | B4: sim; B6: game_ui | 15 |
| 11 | B5, B7 | B5: sim | 8 |
| 12 | B8, C1 | C1: game_ui | 5 |
| 13 | C6 | release | 4 |

**Usage (a guess):** processed tokens, mostly cache reads, from the overhaul's agent records (S about 1-2M, M 2-3M, L 5M,
plus the main session): about 155M. If one 5-hour window holds about 35-45M, the update needs **three to four windows**.
Expect forced pauses near the end of **wave 3**, **wave 6** and **wave 10**. Check use after each wave and stop only at a wave
end; cut by the order in the plan if short.

### Owner decisions settled (2027-01-01)

* Start area: the proposed sheet. Resources (later, map plan) spread so nothing such as fertile soil is miles away, and not
  all handed over at the start.
* Water: predictable, but a hazard if not cared for (rain later). No water infrastructure or spring object; natural
  landforming. Dams are far back burner (perhaps a city that spawns with one, or a new-game option).
* Highways: realistic Washington State practice. Default: SR 112 east and the south-east trunk road, divided 2+2.
* EQ is **economic** quotient: capacity that stands in for money, driven by the job (job by aptitude), unaffected by spending. Its definition is derived from the legacy code, with proposed effects on pay, spending,
  homes, couples and neighbourhoods ([architecture decisions](docs/planning/architecture_decisions.md), "EQ"); change freely.
* People: every one an individual, optimized (needs, trips, leisure, EQ, shifts), in compact columnar shards.
* Households: couples can share a surname, with a small share of other cases; children and roommates later.
* Old saves need no compatibility.

### Owner decisions open (defaults apply if unanswered)

1. Cleanup: may the listed folders and old saves be deleted, and may backups go to the public repo? Default: delete only
   regenerable files; keep saves; no large or private files published.
2. Smaller, from [architecture_decisions.md](docs/planning/architecture_decisions.md): ids shown coded or plain (default
   coded; any efficient form is fine), length of a life (backburner until there is a day, season and year), dam-free flood test values (default 2 m rise in 30 s).

## Next: make it a city

Ordered by what unlocks the most.

1. **Connected map roads.** Turn the region's highways and main roads into real, editable roads, so a new city starts from an outside connection. Today they are scenery.
2. **Intersections.** Finish junction shapes, lane markings, crossings and stop lines. Roads are what players look at most.
3. **Road types as ordered strips.** Drive, bus, bike, parking, tram, median, planting and sidewalk in any order, each side on its own, shareable as a small file. This is where we go past other city builders.
4. **Zoning and lots.** Lots along road edges, with slope and water limits shown through the slope overlay.
5. **Buildings.** One small coastal town set first (houses, shops, harbour sheds), with the same detail-level rules as trees. Nothing ships without a far version. Presets saved like road profiles, editable by the player ([research](docs/research/buildings.md)).
6. **Vehicles and traffic.** Lane following, then junction rules, then queues. Draw cost is budgeted before the first car is added. Debranded analogs, one matching model pipeline for vehicles and civilians ([research](docs/research/vehicles_and_civs.md)).
7. **Services and economy.** Power, water, jobs and money, each with its own map overlay.
8. **Resources on the map.** Fertile soil and the like, part of the map plan: a fair share within a short reach of the
   start, richer ground farther out, none of it all next to the start.

## Later

- Rain, wet surfaces, low cloud and fog banks; seasons
- Night lighting
- Dams (far back burner: spawn with one, or a new-game option)
- Children, roommates and other households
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

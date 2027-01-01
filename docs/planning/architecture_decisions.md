# Architecture decisions: matrices

2027-01-01. Nothing was built or run. **Facts** were read in code or project documents (`file:line` as given there; the legacy
facts come from [legacy_city.md](legacy_city.md)). **Estimates** are paper figures. Scores are judgement: 1 bad to 5 good.
Authority: [owner feedback](../FEEDBACK_beta.md). Baseline: RX 580, 60 fps (16.7 ms a frame). Tracks and project ids:
[next_update_plan.md](next_update_plan.md).

## Settled by the owner (not re-opened here)

* Everyone is an individual: needs, trips, leisure, EQ (**economic** quotient), shifts. Optimized, not every breath.
* Saves are compact **columnar shards**. Old saves need no compatibility.
* Water is predictable but a hazard if not cared for (rain later). No spring object, no water infrastructure; natural
  landforming. Dams are far back burner.
* Couples can share a surname, with some other cases. Children and roommates later.
* Highways follow realistic Washington State practice.

## EQ, the economic quotient (derived from the legacy code)

The owner's old simulation document cannot be fetched; the owner asked for the design to be derived from the legacy code.
**Replaced indivisual funds as to save simulation resources, acts as a capacity, doesnt decrease with spending, increases and decreases based on job, which is done via apptitude and randoms**
**The rules below marked "code" are facts; the meaning and effects are our proposal, to change freely.** They were read in
`sim.rs` (`triangular`, `spawn_civ`, `tick`, `bulk_form_couples`), `random.rs`, `tunables.rs`, `names.rs` and `git show 1f4831b`.

### Rules in the code

| Part | Rule (code) |
|---|---|
| Randomness | No stored random state: `stable_random(id or tick, event number, city seed)` |
| Birth EQ | u = roll in 0.00-0.99; EQ = 0.10 + 0.90 x triangular(u, mode 0.35), kept to 0.01. Range 0.10-0.93, most common 0.42, mean about 0.50. Before `1f4831b` it was flat |
| Aptitude | triangular(u, mode 0.5), fixed for life |
| Base EQ | The birth value, kept |
| Drift | Each tick each person has a 1 in 17 chance (`eq_drift_period`) of -0.02, 0 or +0.02, plus 5 % of the way back to base; clamped 0-1. Rounding swallows the pull within about 0.1 of base |
| Households | Start alone; 60 % initial couples, then 5 % of singles every 100-200 ticks; the household has a mean EQ |
| Deaths, growth | Seeded intervals, counts and picks; growth is capped and paid from food; the dead keep id, EQ and tick |
| Names | Gender and given name from id and seed, surname stored as the id it came from; three lists of 1,000 entries in `names.rs` |
| Movement, saves | Rust path search on road nodes with smooth sidewalk curves (`pathfinding.rs`, `sample_route`); columns sharded by 10,000 rows |

### Meaning and effects (owner, 2027-01-01)

**EQ is a person's economic capacity.** It stands in for money, so that not every dollar is simulated: civilians have no
money. EQ comes from work: the **job** raises or lowers it, and which job a person holds is driven by **aptitude** (fixed
for life). **Spending never changes EQ**; nobody can spend beyond the capacity it gives. City money (B6) is separate.

| Effect | Rule (detail is ours to tune) | Arrives with |
|---|---|---|
| Job | aptitude decides which jobs can be held | B4 |
| Drift | the job pushes EQ up or down; no job pushes down; the pull to the birth value stays | B4, B5 |
| Capacity | EQ caps what a person or household can afford: home tier, shops visited, leisure | B3, B4 |
| Neighbourhood | mean EQ per block is a map view and one input to land value | C1 |
| Couples | close EQ pairs more often (our proposal; seeded weight, never a hard rule) | B5 |

**Changes to the rules:** keep the birth curve and base exactly (same seed, same people). Apply drift once a game day, not
per tick: at 20 ticks a second the present rule rolls each person about once a second. Store EQ finer than 0.01 so that
the pull works. Capacity effects start with homes and jobs (B3, B4).

## Order to decide

| Order | Decision | Must be fixed before | Latest moment |
|---|---|---|---|
| 1 | D1 Generated things: what is saved | D4, D5 | before A10 (it fixes id and save rules) |
| 2 | D2 People simulation | D3, D6, D7, D8 | before A09 |
| 3 | D3 Columnar shard format | A10, every later save | before A10 (save 27) |
| 4 | D9 Water model and D10 water sources | W2 onward, M1 drainage | before W2 (after the W1 prototype) |
| 5 | D4 Parcels and zoning | D5, B1, B3 | before B1 |
| 6 | D5 Buildings | B2, building saves | before B2 |
| 7 | D6 Routing | D7, B4 | before A11 |
| 8 | D7 Vehicle traffic | B7 | before B7 |
| 9 | D8 Junction control | B8 | before B8 |

D9 and D10 do not depend on the city decisions and can be taken in parallel. Reversing cost is highest for D1, D3 and D4:
they end up in saves and ids.

Weights are the same in every matrix so totals are comparable. An equal-weight total is shown as a sensitivity check.

## D1. Procedural generation: save choices or results

**Facts (code and documents).** People's gender, name, aptitude and starting EQ derive from id and city seed (`random.rs`, numbered events). Trees are placed by hash (`forest.rs`). No lot or building generator exists.

* **(a) Choices only.** Save seed, ids and player choices; lots, building looks and names are re-derived.
* **(b) Results.** Generate once and save every lot and building in full.
* **(c) Choices plus a frozen record.** Derive from seed, but save the generator version and the few outputs that define identity (footprint, floors, preset id) once a thing exists. Looks stay derived.

| Criterion | Weight | (a) | (b) | (c) |
|---|---|---|---|---|
| Frame time | 20 | 4 | 5 | 5 |
| Memory | 10 | 5 | 2 | 4 |
| Save format | 10 | 5 | 2 | 4 |
| Player experience | 25 | 3 | 4 | 5 |
| Reuse of legacy code and ids | 10 | 5 | 2 | 4 |
| Build effort (5 = small) | 15 | 3 | 4 | 3 |
| Ease of reversing (5 = easy) | 10 | 2 | 4 | 4 |
| **Weighted total (of 5)** | 100 | **3.70** | **3.60** | **4.30** |
| Same scores, equal weights | | 3.86 | 3.29 | 4.14 |

**Recommendation.** **(c).** A generator change must never reshape a standing city; paint, windows and clutter can still be re-derived. Event numbers are add-only.

**What would change it.** If generators are declared frozen, (a). If players edit most buildings by hand, (b).

**Cheap prototype.** Generate 2,000 footprints from (lot id, seed), change one rule, and check that saved ones do not move. A Rust test, no picture needed.

**Blocks / blocked by.** Blocks D4, D5 and the save rows of D3.

## D2. People simulation: how often each person is processed

**Facts (code and documents).** `Sim::tick` returns early while `sim_events_enabled` is 0 (`sim.rs:404`); movement still runs. Events walk the whole population in one tick. Households are a packed list (pairing grows with the square). The game hour is one real minute at 1x (`godot/app/main.gd:24`), 20 ticks a second. No jobs, needs or shifts exist.

**Estimates (not measured).** A game day is 24 real minutes at 1x. At 100,000 people and about 8 wake-ups each per day that is about 550 wake-ups a second (28 a tick): cheap. The same people making 4 trips a day ask for about 280 routes a second at 1x and 830 at 3x: routing, not needs, is the cost (D6).

* **(a) Every person every tick.** One loop over all columns.
* **(b) Fixed slices.** 1/N of the people each tick; each update covers the time since the last.
* **(c) Scheduled wake-ups.** Each person has a `next_due` tick (end of shift, arrival, need crosses a line) in a timing wheel; between wake-ups state is computed from elapsed time. Slow things (EQ drift, age) stay in daily slices.
* **(d) Crowd plus sampled individuals.** Only some people are real. Ruled out by the owner; listed for the record.

| Criterion | Weight | (a) | (b) | (c) | (d) |
|---|---|---|---|---|---|
| Frame time | 20 | 1 | 4 | 5 | 5 |
| Memory | 10 | 3 | 4 | 4 | 5 |
| Save format | 10 | 4 | 4 | 4 | 3 |
| Player experience | 25 | 3 | 3 | 5 | 1 |
| Reuse of legacy code and ids | 10 | 4 | 4 | 3 | 2 |
| Build effort (5 = small) | 15 | 4 | 4 | 3 | 2 |
| Ease of reversing (5 = easy) | 10 | 3 | 4 | 3 | 2 |
| **Weighted total (of 5)** | 100 | **2.95** | **3.75** | **4.10** | **2.75** |
| Same scores, equal weights | | 3.14 | 3.86 | 3.86 | 2.86 |

**Recommendation.** **(c)**, built on the system split of A09, with (b) for slow attributes. Needs are stored as (value, tick set) and decay by formula. A trip is a departure and an arrival time; position is computed only near the camera.

**What would change it.** If the A13 run shows plain slices (b) keep 100,000 people under budget with shifts and needs, take (b): it is simpler.

**Cheap prototype.** Console only: 100,000 and 1,000,000 fake people with a home, a job, a shift and two needs; record wake-ups per tick, worst tick, memory. Before A09 is built on it.

**Blocks / blocked by.** Blocked by nothing. Blocks D3 (which columns are fast), D6, D7 and B4, B5.

## D3. Save format: columnar shards

**Facts (code and documents).** A save is a folder of JSON; citizens are sharded as rows 0-9,999 (`save.rs:17`, `CITIZENS_PER_SHARD`), households and sites are one file each; every shard is rewritten on every save; written to `.tmp` and swapped (`save.rs:268-371`); `save_world` runs on the main thread (`bridge/src/lib.rs:190`). Current version 26.

**Estimates (not measured).** About 60-100 bytes a living person in binary: 6-10 MB at 100,000, 60-100 MB at a million before compression. JSON is likely 3-5 times that.

* **(a) JSON columns, id-range shards.** Today's format with shard = `id / 10,000`.
* **(b) Own binary columns, id-range shards.** One small file per shard: header (magic, version, row count, then name, type and length per column) and raw little-endian columns, `bytemuck`; optional LZ4. `meta.json` stays text; `cargo start dump` prints any shard.
* **(c) Arrow or Parquet.** A standard columnar library.
* **(d) SQLite.** One database file, rows per person.

| Criterion | Weight | (a) | (b) | (c) | (d) |
|---|---|---|---|---|---|
| Frame time | 20 | 3 | 5 | 4 | 3 |
| Memory | 10 | 2 | 5 | 5 | 4 |
| Save format | 10 | 3 | 5 | 4 | 2 |
| Player experience | 25 | 3 | 4 | 3 | 3 |
| Reuse of legacy code and ids | 10 | 5 | 3 | 2 | 1 |
| Build effort (5 = small) | 15 | 5 | 3 | 2 | 2 |
| Ease of reversing (5 = easy) | 10 | 4 | 4 | 2 | 2 |
| **Weighted total (of 5)** | 100 | **3.50** | **4.15** | **3.15** | **2.55** |
| Same scores, equal weights | | 3.57 | 4.14 | 3.14 | 2.43 |

**Recommendation.** **(b).** Shard = id range, so a person never moves between files. Two files per shard: *identity* (slow) and *state* (fast: place, needs, trip), so movement does not dirty identity. Same layout for households, then lots and buildings by id range. Copy on the main thread, write on a worker, link unchanged files. Skip unknown columns and default missing ones, so adding a column needs no migration code. No loader for versions below 27: refuse with a message.

**What would change it.** If reading saves in a text editor matters more than size and speed, (a). If the game later needs queries over saved history, (d).

**Cheap prototype.** Write and read 1,000,000 rows of 12 columns both ways in a Rust test; compare time and bytes. Half a day, inside A10.

**Blocks / blocked by.** Blocked by D1, D2. Blocks A10 and every later save claim.

## D4. Zoning and parcels

**Facts (code and documents).** `Site {id, pos, kind}` exists with save and bridge buffer; the list is always empty (`sim.rs:76`). Roads have permanent ids and lane and sidewalk geometry. An old plan wanted parcels with deterministic regeneration and stable ids (`PLANNED_FEATURES.md:758-779`). No lot code.

* **(a) Grid cells along roads.** Paint cells about 8 m, up to 4 deep; buildings take 1x1 to 2x3 cells (Cities style).
* **(b) Frontage parcels.** Each road side is cut into parcels (frontage and depth from zone and preset), following the curve; id = (road id, side, slot), stored once built on.
* **(c) Free polygons.** The player draws each lot or district; the generator fills it.
* **(d) Block subdivision.** Find blocks closed by roads and split them recursively.

| Criterion | Weight | (a) | (b) | (c) | (d) |
|---|---|---|---|---|---|
| Frame time | 20 | 4 | 4 | 3 | 3 |
| Memory | 10 | 3 | 4 | 3 | 3 |
| Save format | 10 | 4 | 4 | 3 | 3 |
| Player experience | 25 | 3 | 5 | 3 | 4 |
| Reuse of legacy code and ids | 10 | 2 | 4 | 2 | 2 |
| Build effort (5 = small) | 15 | 3 | 3 | 2 | 1 |
| Ease of reversing (5 = easy) | 10 | 3 | 3 | 2 | 2 |
| **Weighted total (of 5)** | 100 | **3.20** | **4.00** | **2.65** | **2.75** |
| Same scores, equal weights | | 3.14 | 3.86 | 2.57 | 2.57 |

**Recommendation.** **(b).** Curves and our road profiles give clean lots without cell gaps. Zone paint is a brush over frontage; dragging along a road zones it. An occupied parcel keeps its id and shape when the road is edited unless the new road covers it; empty ones are recut. Large sites (farms, harbour) may later use (c) on the same parcel record.

**What would change it.** If players want mostly deep blocks away from roads, add (d) on top. If curved frontage proves fragile, fall back to (a).

**Cheap prototype.** Rust only: cut parcels on a straight, an S-curve, a sharp corner and a junction; draw them as a sheet with `tools/plan_sheet.py` or a test PNG; then split a road and check ids survive.

**Blocks / blocked by.** Blocked by D1. Blocks D5, B1, B3, B6 demand.

## D5. Buildings

**Facts (code and documents).** Nothing exists. Research recommends our own generator with presets saved like road profiles; some roof crates are GPL ([buildings research](../research/buildings.md)).

**Estimates (not measured).** Near 3,000 triangles, far 20. 200 near plus 1,800 far is about 0.64 million triangles before shadows; draw calls are the likelier limit.

* **(a) Imported kit meshes.** Place whole models from CC0 kits or our own.
* **(b) Rust generator of instanced parts.** Footprint, floors, bays, parts, roof; near = instanced parts, far = one box and roof with facade colours; built on a worker.
* **(c) Rust generator of one merged mesh each.** Same grammar, one mesh per building or per cell.
* **(d) Authored shells with procedural dressing.** A few dozen hand or script made shells; generator varies colour, porch, roof, clutter.

| Criterion | Weight | (a) | (b) | (c) | (d) |
|---|---|---|---|---|---|
| Frame time | 20 | 5 | 4 | 3 | 5 |
| Memory | 10 | 3 | 4 | 2 | 4 |
| Save format | 10 | 5 | 5 | 5 | 4 |
| Player experience | 25 | 2 | 5 | 5 | 3 |
| Reuse of legacy code and ids | 10 | 1 | 4 | 4 | 2 |
| Build effort (5 = small) | 15 | 4 | 2 | 3 | 4 |
| Ease of reversing (5 = easy) | 10 | 3 | 3 | 3 | 4 |
| **Weighted total (of 5)** | 100 | **3.30** | **3.95** | **3.70** | **3.75** |
| Same scores, equal weights | | 3.29 | 3.86 | 3.57 | 3.71 |

**Recommendation.** **(b)**, starting with rectangles, flat and gable roofs, one coastal town set. Save preset id, footprint, floors, seed (D1). Every part type has its far form before it ships.

**What would change it.** If B2 cannot hold 60 fps with 2,000 buildings, merge meshes per cell for the middle distance, or take (d).

**Cheap prototype.** 2,000 grey-box buildings from 20 part meshes via MultiMesh on the real map: frame time and VRAM at street, district and skyline views. Do this before writing the grammar.

**Blocks / blocked by.** Blocked by D4. Blocks B2, and C2's service buildings.

## D6. Routing

**Facts (code and documents).** Dijkstra on road nodes, one-way aware, integer costs (`pathfinding.rs`); runs at once on arrival with fresh memory; routes stored as a point every 2 m and all dropped on any road edit (`sim.rs:792`); everyone walks at 8 m/s.

* **(a) A* with queue and cache.** Directed road graph, per-tick budget, routes as road ids, cache by (from node, to node), drop only routes through edited roads.
* **(b) Contraction hierarchy.** `fast_paths`; very fast queries, rebuild after graph changes.
* **(c) Flow fields to popular places.** One field per destination; everyone follows.
* **(d) Two-level graph.** Junction-to-junction within districts plus a highway skeleton.

| Criterion | Weight | (a) | (b) | (c) | (d) |
|---|---|---|---|---|---|
| Frame time | 20 | 4 | 5 | 4 | 5 |
| Memory | 10 | 4 | 3 | 2 | 3 |
| Save format | 10 | 5 | 5 | 4 | 4 |
| Player experience | 25 | 4 | 3 | 3 | 4 |
| Reuse of legacy code and ids | 10 | 4 | 3 | 2 | 3 |
| Build effort (5 = small) | 15 | 4 | 2 | 3 | 2 |
| Ease of reversing (5 = easy) | 10 | 4 | 3 | 3 | 3 |
| **Weighted total (of 5)** | 100 | **4.10** | **3.45** | **3.10** | **3.60** |
| Same scores, equal weights | | 4.14 | 3.43 | 3.00 | 3.43 |

**Recommendation.** **(a)**, on a worker, with the graph built so that (d) can be added. Walker and driver costs differ. This is A11.

**What would change it.** If queued routes fall behind at the target population (D2 figures), add (d), or (b) for the untouched map highways.

**Cheap prototype.** Benchmark 1,000 random routes on a generated 10,000-node graph and on the map highways. An hour.

**Blocks / blocked by.** Blocked by D2. Blocks D7, B4.

## D7. Vehicle traffic

**Facts (code and documents).** No moving vehicle ever existed. Lane points, direction, speed, turn connections and dead-end U-turns exist (`roads.rs:2043-2148`, `junction.rs:788`, `dead_end.rs`). Every person is currently uploaded every frame (`godot/app/citizens.gd`).

* **(a) Every car fully simulated.** IDM car following everywhere.
* **(b) Two tiers by distance.** Near the camera: lane following and IDM. Elsewhere: the same trip as a timed run over road ids, adding to per-road counts that slow later trips.
* **(c) Road queues everywhere.** Each road is a queue with capacity; cars near the camera are drawn from queue positions.
* **(d) Flow only.** Volumes per road, decorative cars.

| Criterion | Weight | (a) | (b) | (c) | (d) |
|---|---|---|---|---|---|
| Frame time | 20 | 2 | 5 | 5 | 5 |
| Memory | 10 | 3 | 4 | 4 | 5 |
| Save format | 10 | 3 | 5 | 4 | 5 |
| Player experience | 25 | 5 | 4 | 3 | 1 |
| Reuse of legacy code and ids | 10 | 3 | 4 | 3 | 2 |
| Build effort (5 = small) | 15 | 3 | 3 | 4 | 5 |
| Ease of reversing (5 = easy) | 10 | 3 | 3 | 3 | 2 |
| **Weighted total (of 5)** | 100 | **3.30** | **4.05** | **3.75** | **3.40** |
| Same scores, equal weights | | 3.14 | 4.00 | 3.71 | 3.57 |

**Recommendation.** **(b)**, with capacity per road from (c) so jams exist off screen. Every car belongs to a household and every trip to a person. Lane changes (MOBIL) later.

**What would change it.** If arrival times visibly jump at the tier edge, use (c) for both tiers. If the A13-style run shows (a) fits, take (a).

**Cheap prototype.** Console: one road with a bottleneck run in both tiers; compare arrival times. Godot: 1,000 instanced boxes following lanes for draw cost.

**Blocks / blocked by.** Blocked by D2, D6. Blocks B7, D8.

## D8. Junction control

**Facts (code and documents).** Lane connections exist; no control of any kind.

* **(a) Reservation with stop and yield.** A car enters only with a free path and room on the exit; priority by road class.
* **(b) (a) plus fixed-cycle signals.** Signals at big junctions, automatic by class, player override.
* **(c) Physical gap acceptance.** Each driver judges gaps from speeds.

| Criterion | Weight | (a) | (b) | (c) |
|---|---|---|---|---|
| Frame time | 20 | 4 | 4 | 2 |
| Memory | 10 | 4 | 4 | 3 |
| Save format | 10 | 5 | 4 | 4 |
| Player experience | 25 | 3 | 5 | 4 |
| Reuse of legacy code and ids | 10 | 3 | 3 | 2 |
| Build effort (5 = small) | 15 | 4 | 3 | 2 |
| Ease of reversing (5 = easy) | 10 | 4 | 4 | 3 |
| **Weighted total (of 5)** | 100 | **3.75** | **4.00** | **2.90** |
| Same scores, equal weights | | 3.86 | 3.86 | 2.86 |

**Recommendation.** (a) and (b) are close (equal weights favour (a)). **(b).** Build (a) first; it is also what prevents gridlock. Signal warrants and lane use follow Washington practice where it is cheap.

**What would change it.** If B8 is cut, (a) alone ships with B7.

**Cheap prototype.** Four-way at full load for 10 game minutes in a test; no deadlock.

**Blocks / blocked by.** Blocked by D7.

## D9. Water model

**Facts (code and documents).** No physics water exists. Sea is a disc at y = 500 that fills any low ground; 328 map rivers and 16 lakes are drawn once; player lakes are searched after edits on the main thread ([water design](water_design.md)).

**Estimates (not measured).** A 1 km2 basin 5 m deep takes 8 hours to fill at the largest river's real flow, so all filling is sped up.

* **(a) Physics everywhere.** GPU shallow water over the map.
* **(b) Physics in a window.** Same, near the camera.
* **(c) Connected water, animated.** Basins fill to the rim and spill; rivers link them; the result is known at once and shown arriving.
* **(d) Connected water plus inflow and capacity.** (c), where each basin and channel also has an inflow and an outlet capacity. Rain or neglect raises levels along known flood shapes; a local wave effect may come later.

| Criterion | Weight | (a) | (b) | (c) | (d) |
|---|---|---|---|---|---|
| Frame time | 20 | 1 | 2 | 5 | 5 |
| Memory | 10 | 1 | 3 | 5 | 4 |
| Save format | 10 | 1 | 2 | 5 | 4 |
| Player experience | 25 | 4 | 3 | 3 | 5 |
| Reuse of legacy code and ids | 10 | 1 | 1 | 5 | 4 |
| Build effort (5 = small) | 15 | 1 | 1 | 4 | 3 |
| Ease of reversing (5 = easy) | 10 | 1 | 2 | 4 | 4 |
| **Weighted total (of 5)** | 100 | **1.75** | **2.10** | **4.25** | **4.30** |
| Same scores, equal weights | | 1.43 | 2.00 | 4.43 | 4.14 |

**Recommendation.** (c) and (d) score almost the same; (d) is (c) with two more numbers per body of water. **(d)**, delivered as (c) now with the inflow and capacity numbers in the data from the start. It gives the owner both "predictable" (the flood shape can be shown beforehand) and "a hazard if not cared for".

**What would change it.** If the W1 prototype feels fake at any speed, test a 512x512 GPU window (b) before W2.

**Cheap prototype.** W1 as planned (dam-like wall and trench, owner judges), plus one run where a lake level rises 2 m over 30 s and floods flat ground.

**Blocks / blocked by.** Blocked by nothing. Blocks W2-W7, M1 drainage, C4.

## D10. Water sources without a spring object

**Facts (code and documents).** Rivers are fixed ribbons; `rivers.rs` can plan and carve a new one from a path; flow figures come from the map (`flow.rs`). The owner rejects infrastructure and a single-point spring look.

* **(a) Map water only.** New water only by connecting trenches to existing rivers, lakes or sea.
* **(b) Natural headwaters.** The player shapes a valley or channel; where enough ground drains into a hollow (catchment area) water gathers: wet ground, small streams joining. No placed object.
* **(c) Headwater brush.** Paint a broad wet headwater area with a strength; stored as a mask; streams gather out of it.
* **(d) Point spring.** A placed object with a rate. Rejected by the owner.

| Criterion | Weight | (a) | (b) | (c) | (d) |
|---|---|---|---|---|---|
| Frame time | 20 | 5 | 4 | 5 | 5 |
| Memory | 10 | 5 | 3 | 4 | 5 |
| Save format | 10 | 5 | 4 | 4 | 5 |
| Player experience | 25 | 2 | 5 | 4 | 1 |
| Reuse of legacy code and ids | 10 | 5 | 3 | 4 | 3 |
| Build effort (5 = small) | 15 | 5 | 2 | 4 | 4 |
| Ease of reversing (5 = easy) | 10 | 5 | 3 | 4 | 3 |
| **Weighted total (of 5)** | 100 | **4.25** | **3.65** | **4.20** | **3.45** |
| Same scores, equal weights | | 4.57 | 3.43 | 4.14 | 3.71 |

**Recommendation.** (a) scores highest only because it is nearly free, and it gives no new water away from rivers; build it
first (it is W5). Then **(c)** on top of (a): it is landforming, reads as natural ground, and is cheap and predictable. (b) becomes attractive when rain exists, since both need catchments. Drawn as seeps and converging rills, never a fountain point.

**What would change it.** If the owner wants no painted source at all, (a) now and (b) with rain.

**Cheap prototype.** On the W1 scene, gather a headwater patch into a stream and judge the look; compute catchment area for one 4 km window and time it.

**Blocks / blocked by.** Blocked by D9. Blocks W6.

## Smaller choices, no matrix needed

| Choice | Take | Why |
|---|---|---|
| Ids | Numbers inside, id-to-row maps, one Rust type per kind (A07); never reused | Legacy strength; every decision above refers to ids |
| EQ storage | Keep the column and its seeded birth value; finer than 0.01 | Economic meaning and effects as derived above |
| Households | Rows with member list and `home`; surname by source id | Allows differing surnames and any pairing now, roommates and children later |
| Clock | One clock in the sim (B4) | Shifts, trips and bills need it |
| Highways | 2+2 divided, grass median, built to WSDOT practice | Check widths in the WSDOT Design Manual before M3; not checked here |

## What is still unsure

* Every frame and memory figure above is an estimate until D2, D3, D5 prototypes and the A13 run.
* The meaning and effects of the economic quotient are derived and proposed (above), not confirmed by the owner.

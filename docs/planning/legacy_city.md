# Legacy city mechanics: what we had, what survives, how to bring it back

Inventory of 2027-01-01, branch `overhaul` at `28d5660`. Source and git reading only: nothing was built or run.

* **Fact** = read in code, a commit or an old document. **Inference** = our judgement or a calculation; always marked.
* `sim.rs` and friends are in `crates/sim/src/`. `git show <commit>:<path>` opens the old versions.
* Read beside [the minimum playable city](../research/next_update/07_city_basics.md) and [vehicles and civs](../research/vehicles_and_civs.md).

## Bottom line

1. **Most of it was never lost.** Ids, names, EQ, aptitude, households, couples, deaths, sharded saves and sidewalk routing
   are all in the current code. They are switched off, have no input, or are not shown.
2. **The off switch is one line**: `sim_events_enabled == 0` returns early from `Sim::tick` (`sim.rs:404`). Off since
   `1aa0c68` (2026-11-29). The game never reads `config.json`: it starts cities from `Tunables::default()`
   (`crates/bridge/src/map_importer.rs:30`), and no screen changes the switch. Only the console runner can.
3. **Do not just flip it.** On a new map city the code allows 10 births (100 food at 10 each), then food is gone while deaths
   go on, so the city dies out. People also appear within 100 m of the map's centre, whatever is there.
4. **Two things were really removed**: coded public ids (`6731d83`) and the ten test sites (`1409582`).
5. **Two things never existed in the history we searched**: jobs, and moving vehicles. Only plans, and static grey blocks on
   lanes (`b66384b`).
6. **What made it special** (inference): every person is a permanent number. Gender, name, aptitude and starting EQ follow
   from that number and the city seed, so a whole life costs a few bytes and can always be re-derived.

## State at a glance

| Idea | State today | Verdict |
|---|---|---|
| Permanent ids, never reused | Live | Keep; add fast lookup and one id rule for everything |
| Coded public ids (`7KQ2...`) | Removed `6731d83` | Restore as display only; owner's call |
| Seeded randomness with numbered events | Live | Keep; the core of the design |
| Names and married surnames | Live | Keep; fix the dead, clean the lists |
| EQ and aptitude | Born live, drift off, shown nowhere | Keep; give them effects and show them |
| Households and couples | Code live, pairing off | Keep the idea; rewrite storage |
| Growth, food, death, graveyard | Off | Keep as event slots; replace the rules |
| Shard saving, atomic swap | Live | Keep; change what a shard means |
| Sidewalk walking and routing | Live, only for dev-spawned people | Keep the geometry; rewrite the scheduling |
| Sites | Type, save and buffer live; list always empty | Grow into buildings |
| Jobs | Idea only | New, on old ids |
| Vehicles | Idea plus usable lane geometry | New |
| Procedural generation | Live for trees and names; rest idea only | Same method for lots and buildings |
| Console runner, invariants | Live | Keep; make it the proving ground |

## 1. Ids and naming

**What it was (fact).**
* `next_civ_id` only counts up; an id is never reused, alive or dead. Shown as nine digits, `000000042` (`sim.rs:669`), up to
  999,999,999 (`sim.rs:31`).
* The first version also had **public codes** (`d94eac7`, removed `6731d83`): the number and a type tag were scrambled by a
  key derived from the city seed and written as ten characters without look-alike letters. Every id looked unrelated to its
  neighbour, was unique, needed no storage, and carried its type (`TYPE_CITIZEN = 1`). See
  `git show 6731d83^:crates/sim/src/simc.rs`, lines 38-145.
* The same rule spread: households, sites, road nodes, segments, profiles, planted trees and rivers all have their own ids.
  Roads once used "id = position in the list" and were converted in December (`3ee464f` to `f5a0d24`, `06db40a`).

**Why special (inference).** A person can be referred to forever: by a building, a grave, a family tree, a save, a player.

**Broken or unscalable (fact).**
* Finding a person or household by id scans the whole list (`civ_ids.iter().position`, `household_ids.iter().position`;
  `sim.rs:330-541`, `589-592`, `676`, and in `crates/bridge/src/api/citizens.rs`). Roads already have the fix: an id-to-row map.
* Plain `u32` everywhere, so a household id passed as a person id compiles.

**Do.** Keep numbers inside. Add an id-to-row map kept through `swap_remove`, a separate Rust type per kind, and one written
rule: never reused, never a row number, type tag reserved. Restore the code as a *display* function if the owner wants it: the
commit gives no reason for its removal beyond the speed milestone, and it was never written to saves.

## 2. Seeded randomness and sim events

Two different things share the name.

**Event numbers (live).** `stable_random(entity, event, seed)` (`random.rs`): no random state, no order dependence. Each decision
has its own `EVENT_*` number (`sim.rs:10-30`, 1-22 with 15 and 16 unused). Same seed, same people: tested (`lib.rs:66`).
Trees now use the same method (`forest.rs:132`). It is special because it runs in any order, on any thread, or late, with the
same answer. **Keep as is. Event numbers are part of the save format: add, never renumber.**

**The switch (off).** `sim_events_enabled` gates EQ drift, couples, deaths and growth as one block. Movement runs regardless.

**Broken (fact).**
* One switch for four systems, a `u32` used as a yes/no.
* `tick()` returns early when growth is not due (`sim.rs:445`), so anything added after growth would be skipped.
* Every event walks or scans the whole population in one tick.
* Settings live in each save's `meta.json`. **Changing the default will not wake old cities.** All the saves checked have it off.
* The old roadmap wanted a design note and tests before re-entry (`PLANNED_FEATURES.md`, 0.07 PR 2). That still holds.

**Do.** Ordered systems (move, drift, couples, deaths, arrivals), each with its own switch and its own share of people per tick.

## 3. Citizens: EQ, aptitude, origin

**What it was (fact).** One column per attribute (`sim.rs:44-62`), created in `spawn_civ` (`sim.rs:197`).

| Attribute | Rule |
|---|---|
| EQ | At birth 0.10-0.93, most common about 0.42, kept to two decimals; life can take it from 0 to 1 |
| Base EQ | The birth value. Each person drifts about 1 tick in 17: -0.02, 0 or +0.02, plus a 5 % pull to base (`sim.rs:408-428`) |
| Aptitude | 0-1, most common 0.5, fixed for life |
| Native | Born here or moved in |
| Gender, given name, surname | Derived from the id; gender is also stored |

Added in `1f4831b` (names, aptitude, EQ fix). Statistics exist (`population_stats`, `sim.rs:708`) and only the console shows them.

**Why special (inference).** A temperament that moves with life but remembers who the person is. Other city builders mostly
show happiness and education.

**Broken (fact).**
* Nothing reads EQ or aptitude. No effect on couples, deaths or anything else.
* The old inspector showed id, gender, native or immigrant, EQ and aptitude (`git show master:godot/hud.gd`, line 88). The new
  one shows name, alive, born here and birth name (`godot/ui/inspector.gd:43`), though the bridge still sends the rest.
* Rounding to 0.01 cancels the pull whenever a person is within about 0.1 of base, so the pull only acts as an outer limit.
  A small copy of the rule gave a typical offset of 0.06 and 0.18 at most.
* No age, no children, no parents. "Native" people appear as single adults.

**Do.** Keep all columns. Store finer EQ, round for display. Put EQ, aptitude, id and household back in the inspector early:
cheap, and it restores the feel. Effects proposed below in "Uses for EQ".

## 4. Names and surnames

**Fact.** `names.rs`: 1,000 entries each, but only 353 female, 239 male and 258 surnames are distinct (the old roadmap calls the
repeats intentional; they weight common names). Surname is stored as **the id it came from** (`civ_surname_from`), so marriage
passes a name by copying one number, and the birth name is always recoverable (`05d8395`).

**Broken (fact).** The dead revert to their birth surname (`sim.rs:702`), because graves keep only id, EQ and tick. The woman
always moves and takes the man's name (`sim.rs:600-605`). Editing or reordering a list renames people in every existing city.

**Do.** Keep the surname-by-id trick: it is the seed of family trees. Lock the lists, or store a list version in the save.

## 5. Households and couples

**What it was (fact).** Everyone starts as a household of one. `bulk_form_couples` shuffles singles by seed and joins a share of
them every 100-200 ticks; empty households go. Widowed people become single again. `7fbd12e`-`65f9191` fixed the column bug.
Households have id, members and a mean EQ.

**Unscalable (fact).** Members are one packed list with start offsets. Adding or removing one person shifts every later entry and
offset, and finding the household scans first. Checking who is single does that for every citizen.

**Inference.** Pairing cost therefore grows with the square of the population; this is the first thing to fail at tens of thousands.

**Do.** Keep the household as *the* unit that owns a home, money and vehicles. Rewrite storage: household rows with a small
member list, and the packed list only as a save format if it stays useful. Add `home` to the household, not the person.

## 6. Growth, food, death

**Fact.** Growth every 35-45 ticks, 0-3 people, limited by a cap (50) and food (10 each). Deaths every 95-105 ticks, 0-2, victims
picked by random row. The dead move to their own columns; the oldest tenth is dropped past 10,000 (`940ee80`). `total_deaths`
always stays right. The first version's comment already planned weighted victims by "eq, age, health".

**Inference.** At 20 ticks a second these are demo rates: about one birth event every two seconds.

**Do.** Keep the slots, seeded rolls, graveyard and counters. Replace food with homes, jobs and a connection to outside.
Replace random death with age. Save more of each dead person (name source, household, aptitude). Pick people by id, not by row,
or the result changes with list order.

## 7. Shard saving

**What it was (fact).** A save is a folder: `meta.json`, then `citizens/alive/000/data.json`, `001` and so on, 10,000 people
each, with one line per column; `citizens/dead/`, `households/`, `sites/`, `roads/`, `terrain/`, `forest/`. It is readable by eye.
Written to `.tmp`, swapped through `.bak`, with the old one restored if the swap fails (`save.rs:268-371`). Shards arrived in
save version 2 (`d94eac7`); the atomic swap in `142f265`. The owner's milestone in `6731d83`: one million people, 1.5 s, with two columns;
today there are ten. Now version 26 (`save.rs:15`), loads 17 and up.

**Why special (inference).** A damaged or odd city can be opened, read and repaired in a text editor, and size is bounded per file.

**Broken or unscalable (fact).**
* A shard is "rows 0-9,999 right now". Deaths swap rows, so people move between shards, and every save rewrites every shard.
* Households and sites are one file each, not sharded.
* `save_world` runs on the main thread (`crates/bridge/src/lib.rs:190`, called at `godot/app/main.gd:273`, also by autosave).
* Loading checks that household members are unique and that counts match. It does not check that the members are the living
  people, or that each person's household agrees. `check_invariants` (`sim.rs:536`) does most of that and is called only in tests.
* Loading refuses a save if any person column is missing, so each new column needs a migration line.
* Routes are not saved: after loading (or any road edit, `sim.rs:792`) a walking person heads straight for the target across country.

**Do: make the shard mean something (inference, recommended).**
* Shard = id range: `id / 10,000`. A person stays in one shard for life. Old files load with the same code, since ids are inside.
* The same shard is the unit for **saving, ticking and threading**: update a few shards per tick, save only changed ones.
  Unchanged files are hard-linked, as `map.bin` already is (`save.rs:314-322`).
* Split slow columns (who they are) from fast ones (where they are). Otherwise walking marks every shard as changed.
  Store only people currently travelling; everyone else is "at home" or "at work".
* Copy the state quickly, write on a worker thread.

## 8. Pathfinding and movement

**What it was (fact).** `2dec3b1`-`caa6d95` (2026-12-19): shortest path over road nodes with whole-number costs and ties broken by
id, so results repeat (`pathfinding.rs`). The path becomes points on the **sidewalk**, on the correct side, with smooth curves at
corners (`sample_route`, `sim.rs:1133`). Selecting a person draws their remaining route (`select_tool.gd:290`).

**Why special (inference).** People use the real sidewalk of the real road profile, so our road types matter to them.

**Broken or unscalable (fact).**
* Only people added from the developer menu get a route. After it ends they pick a random point within 100 m of the map centre
  and walk there in a straight line, because there are no sites.
* Everyone walks at 8 m/s (29 km/h), at car cost, and obeys one-way streets.
* Routes store a point every 2 m. **Calculated:** a 20 km route is about 10,000 points or 120 KB for one person.
* The search runs at once on arrival, with fresh memory each time; the nearest junction is found by scanning all
  (`sim.rs:1028`), though `Roads::pick_node` has a grid lookup.
* Every road edit drops every route. Nothing is queued.
* People are drawn at terrain height (`citizens.rs:31`), so under bridges, not on them.
* Every person is uploaded every frame, near or far, moving or not (`godot/app/citizens.gd`).

**Do.** Keep `segment_cost` and the sidewalk and corner geometry. Rewrite around them: routes as a list of road ids, points made
only near the camera; a queue with a limit per tick; walker and driver costs; reroute only when the route's own roads change.

## 9. Sites and jobs

**Fact.** `Site {id, pos, kind}` with home, shop, industry, service (`sim.rs:76`). `fab6acf` placed ten; people walked between them
at random. Renamed from Node in `65f9191`, defaults removed in `1409582`. Save, load and bridge buffer still work on an empty list;
nothing adds sites or draws them. The old roadmap says `Site` "becomes a real building type with properties (workers, residents,
production)". No job code was found in any commit.

**Do.** Keep `Site` and its ids as the bridge to buildings: add lot, road segment, capacity and residents or workers. A job is then
a person id held by a site. Aptitude finally gets a use. Inference: store the link once (`work` on the person), count from it.

## 10. Vehicles

**Fact.** Plan: a `CivMode` of walker or driver, one branch in `sample_route`, drivers on the rightmost lane (roadmap at `caa6d95`).
Road profiles already give lane points, direction, speed and turns: `lane_point`, `default_lane`, `nearest_lane`
(`roads.rs:2043-2148`), `lane_connections` (`junction.rs:788`), dead-end U-turns (`dead_end.rs:75`). Only debug lines and road
drawing use them. The grey vehicle blocks in the old `debug_paths.gd` were decoration.

**Do.** Rewrite as real traffic on that geometry. The lane tools are the asset; keep them. Give a vehicle an id and an owning
household, so a car on the road is somebody's.

## 11. Procedurals

**Fact.** Found: names and people from the seed; tree placement by hash (old `vegetation.gd`, now `forest.rs`); old procedural trees
(`backups/2026-12-31_pre_overhaul/godot/tree_species.gd`); planned parcels with "deterministic regeneration" and stable ids
(`PLANNED_FEATURES.md:758-779`); planned procedural roads and buildings. No old town or terrain generator was found.

**Do.** Same rule everywhere: lots from road ids, building look from lot id and seed, shop name from its owner's surname. Save
choices, not results.

## 12. Smaller things worth keeping

* **Console city** (`cargo start`): new, load, spawn, inspect, households, stats, tune. New systems proved here first. It still works on
  the flat world only (fact: `runner/src/main.rs:260`).
* **Simulation without Godot**, fixed 20 ticks a second, integer costs, invariants tested after hundreds of ticks.
* **Every refusal and count is honest**: money and demand show dashes, not invented numbers (`godot/app/modules.gd`).
* `SpatialGrid` (`git show 65f9191:crates/sim/src/spatial.rs`): small "who is near" helper, removed unused. Handy for picking people.
* Two clocks exist: simulation ticks, and the day and hour in Godot (`godot/app/main.gd:210`, a game hour is a real minute at 1x).
  Shifts, age and bills need one clock, in the simulation.

## Uses for EQ (all inference, for the owner to choose)

Steadiness after bad news; who pairs with whom; patience in traffic; service jobs; noise complaints; a neighbourhood mood map.
Recommended first two: **couples** (close EQ pairs more often) and **neighbourhood mood** (mean per block, moved by home, work and
commute). Both show on screen and need no new attribute.

## Order to bring it back (proposal)

### Foundation repair: same behaviour, sound underneath

| # | Step | Done when | Size |
|---|---|---|---|
| L1 | Id rule, id-to-row maps, typed ids | No id scans left in `sim.rs` or the citizen bridge | M |
| L2 | Household storage rewrite; two-way checks on load | 100,000 people pair and die without the tick growing with the square | M |
| L3 | `tick` split into ordered systems, one switch each, people in slices | Old seed tests pass or are re-recorded with a reason | M |
| L4 | Shard = id range; save only changed shards; write off the main thread | Save with one changed person rewrites one citizen shard | M-L **[save]** |
| L5 | Route queue, road-id routes, grid lookup, walker rules, height on bridges | An edit reroutes only affected people | L |
| L6 | Inspector: id, EQ, aptitude, household and partner, click to jump | Shown for living and dead | S |
| L7 | Console scale run: 10 k, 100 k, 1 M people; tick, save and memory written down | Numbers in `docs/` before any budget is promised | S |

Order: L1, then L2 and L3, then L4. L5 and L6 can run beside L4. One owner at a time for `sim.rs` and `save.rs`.
Sizes are judgement, in the scale of [the update plan](next_update_plan.md).

### Trunk: basic city mechanics on top

1. Lots and sites from road frontage, with stable ids.
2. Households arrive by the highway connection and need a vacant home. Food and the 50-person cap go.
3. Jobs on sites; home, work and shop trips; the clock moves into the simulation. Demand bars read these counts.
4. Events on again, one at a time: drift, couples, then age-based death and births into families.
5. Money in whole numbers, replacing food.
6. Cars: owner, lane following, junctions. Distant traffic counted, not simulated car by car.

### Later: branches and leaves

Family trees and graveyard, school and aptitude growth, careers, neighbourhood mood map, search by id or name, named shops,
buses, more procedural variety, sharing one citizen or family as a small file.

## Save-format consequences

| Change | Effect |
|---|---|
| Id-range shards | Old person files still load; row order changes, so picks by row must become picks by id first |
| Linked, unchanged shards | The folder swap stays; fall back to writing when linking fails, as the map does |
| New columns (age, home, work) | Loader needs a default for saves that lack them; the household list needs the same |
| Sharded households and sites | Read the old single file when the folder has no shards |
| Typed ids | No change on disk |
| Coded ids | No change; derived from id and seed. The seed must then never change |
| EQ stored finer | Old values load as they are |
| Event switches | Live in the save: old cities need an explicit rule at load, on or off |
| Renumbered events, edited name lists | Would silently change people. Forbid, or version them |

* Bundle L1-L4 into **one** save version, then lots, homes and jobs into a second. The water and road work also claims versions, so
  agree the numbers first.
* All 15 local saves have no sites, and only Test1 has ever had people (10), so the real migration risk today is small
  (fact: ids read from each `meta.json`).
* Keep JSON until L7 is measured. Binary may be faster, but readable shards are part of what made this special.

## Questions only the owner can answer

Answered 2027-01-01 ([feedback](../FEEDBACK_beta.md)): EQ is **economic** quotient, not emotional as read above (derived
definition in [architecture decisions](architecture_decisions.md)); everyone is an individual; columnar shards; couples may
share a surname; old saves need not load.

1. **What is EQ to you?** We read it as emotional quotient; no document says. What should it change first?
2. **Ids on screen:** plain `000000042`, or the old coded style? It was removed on purpose in November; was that speed or taste?
3. **Shards:** is the value the readable folders, the speed, or both? Is shard = id range right, or did you picture map areas?
4. **How many people should be real?** Every citizen an individual up to what number, before we count the rest as a crowd?
5. **Time:** how long is a life in play time? Do people age, have children and die, or is death mainly turnover?
6. **Households:** keep man-and-woman couples with his surname, or any couple and either surname?
7. **Jobs in old code:** we found none. Was there a version outside this repository?
8. **Old cities:** should events wake up in existing saves, or only in new ones?

## Five-line report

1. The legacy city is mostly still in the code, switched off by one line; only coded ids and test sites were removed, and jobs and traffic never existed.
2. Worth protecting: permanent ids, people derived from id plus seed, surnames by id, readable shards, real sidewalk routes, the console city.
3. Not fit to switch on: food runs out, people gather at the map centre, id scans and packed households fail at scale, saving blocks the game.
4. Repair first (L1-L7): ids, households, tick systems, id-range shards, route queue, inspector, scale run; one save version.
5. Then the trunk: lots, arriving households, jobs and trips, events one by one, money, cars. EQ needs its meaning from the owner first.

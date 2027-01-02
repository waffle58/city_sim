# Beta playtest feedback (user, 2027-01-01, on 0.05-26-Overhaul-Beta)

The user's notes, not yet reproduced:

1. Wind layers are not working. (Which view or effect is meant still needs checking in game.)
2. River layers are lagging.
3. The water tool is not yet as good as the one in Cities: Skylines.
4. Loading from the editor draws the UI outside the screen. The window-size test passed, so it misses this case.
5. "Most of what you mentioned": the unverified beta checks and known gaps in [COVERAGE.md](COVERAGE.md).

Decisions: sound is not needed yet.

Note on scope: 3 is a quality bar, not a single bug.

## Answers and direction (user, 2027-01-01, after the first 0.06 draft)

* "Wind layers" and "river layers" mean the **map views** (wind, water flow).
* Water needs **its own update**. Physics water is just laggy. Needed in time: dam filling, or proper lake and river
  filling, and proper trenches with no water clipping. Whether physics or another approach: water spawn points plus
  "smart flow". A tricky decision, still open.
* Tunnels can move later **inside the update**: 0.06, 0.07 and more are bundled into **one large update done in one
  session**, about the same quantity of work as the overhaul. Take the overhaul, quantify it, and give the next
  roadmap an equal numerical quantity of projects.
* Editor UI and launching: do whatever is needed. A shortcut in the project folder that opens the game without
  cargo or Godot is welcome.
* The cut-first list is accepted, but the update can be very expansive.
* The tree picture: half the trunk is built but damaged. **Repair the foundation, finish the trunk (basic city
  mechanics); branches and leaves are further features and extras.** This brings basic city mechanics into scope.
* Basic city mechanics (user, same day): **take them slower and lean heavily on legacy ideas and code**, much of it once
  in `sim.rs` and disabled via sim events: civ pathfinding, old roadmaps, procedurals, vehicles, jobs, households, EQ
  values, ids, shard-based saving. The **foundation-repair stage** must implement these ideas (the shards, the ids, the
  general feel and cleanness); they are what make the game special. Inventory: docs/planning/legacy_city.md.

## Map and tools (user, same day)

* Move the **start area** to the spot directly south of the actual cape: the seaside area with a **crescent beach**,
  nice and flat (probably Hobuck Beach on Makah Bay; confirm with the user on a marked sheet). It gets **handcrafted
  flattening and tree removal**, not just a circle.
* **More grassland**: use satellite imagery / land cover to find natural grasslands and farms and add them,
  turning artificial farmland into natural grass plains. Faking it is fine.
* **More roads**: more two-lane roads like state highways, and one or two "big" highways. Needs **grass medians**.
* A **prop brush** that adds and clears: driftwood, trunks, random junk, and optionally removes or adds grass.
* **Correction** (user): the start area is **not on the beach**. It is an off-shoot from a **forest-bound highway**; the
  existing beach highway stays as it is. Highways with external connections must **run outside the playable area** and
  be wide enough not to bottleneck. Later ("overhaul #2") they end far out of view, with a spawn point there.
* Housekeeping (user, same day): **reorganize the code, remove temporary and scrap code**, and back it up to git cloud
  before deleting where needed, to save local storage. Belongs to the foundation-repair stage.

## Decisions and a new bug (user, same day)

1. **Start area:** the proposed sheet looks great. Resources (not in the game yet; a map-plan matter) must be spread so a
   player need not go miles for, say, fertile soil, but not everything handed over next to the start.
2. **Water:** predictable, but a hazard if not cared for (think of when rain is added).
3. **Highways:** whatever is most convenient and realistic, by real Washington State practice, not the cape specifically.
4. **EQ means economic quotient.** Read the legacy files for it; if there is no definition, ask the user, who can find a
   large one.
5. **People:** all simulated individually but optimized (not every breath): needs, trips, leisure, EQ, shifts and the
   like, saved in compact **columnar shards**.
6. **Households:** couples can share a surname, with a small random share of other cases (such as differing surnames or
   same-gender couples). Children and non-couple households (roommates) later. **Old saves do not matter**: the game is
   only for the user and the assistant, no compatibility needed.
7. **Water sources:** no infrastructure. Custom natural landforming; no single "spring" object look. Dams come later
   (a city could spawn with one, or a new-game option for more or less); **far back burner**.

**Bug:** god rays and through-canopy light are sometimes aggressive in flat areas. They seem tied to region, not to the
presence of trees: some areas, even felled forest, still look as if sun bleeds through. Make rays there project from the
sun, **directionally**. Add a **full dev tool** for weather (for now clouds and wind direction; wind should be
**regional**), time of day and such. Ground and foliage lighting should be realistic, golden or not according to weather
and time, with proper scattering and ambient light.
* **EQ / sim document** (user): cannot be fetched; **derive it from the legacy code**. The old sim used efficient
  Rust-side pathfinding, random curves, EQ, columnar save shards, a basic vertical slice of households, deaths and
  growth, and names (`crates/sim/src/names.rs` holds many).
* **EQ** (user): derived from work, a way to avoid simulating every dollar. Civilians have no money simulated; EQ is
  their capacity, driven by their job; spending does not affect it (they cannot spend without capacity); the job raises
  or lowers it and the job is driven by aptitude. **IDs** may show in whatever form is most efficient (only a developer
  sees them). **Length of a life** is backburner until there is a day, season and year.
* **Backups** (user): keep in `BACKUP/`, which the user flushes elsewhere now and then.
* **Painted paths** (user, two screenshots): many ground paths follow roads or trails. The winding forest ones look good;
  keep them. Ones that clearly follow a **city street grid** look bad (inland of a beach).

## Later critiques (user, 2027-01-01, in passing)
* The LOD seam between the far canopy (false canopy) and real trees is very noticeable, although smoothed.
* Water: streams look good and clear. The **ocean is too bright**, worse with the shallow sea floor. (A) Deepen the sea
  floor: deep enough for future ships not to bug out, shallow enough to stay optimized. (B) Darken the ocean to match
  the real Pacific **without ruining lakes or rivers**.

## Later direction (user, 2027-01-01)
* Make sure the proposed highway work (M2, M3) and the new start location (M1) get done.
* Grass plains need work: harsh LODs, clutter, badly placed scatter (too many rocks and fallen trees in a field).

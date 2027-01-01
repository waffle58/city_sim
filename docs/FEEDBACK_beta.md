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

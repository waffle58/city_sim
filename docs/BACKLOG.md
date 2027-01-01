# Backlog (checked against current source)

Built from BUGS.md and PLANNED_FEATURES.md, checked by Grep against crates/ and godot/. Items whose files no longer exist were dropped. Originals are unchanged.

## Bugs and debt still present

- `Sim::check_invariants()` is only called from tests, not at runtime: crates/sim/src/sim.rs:533, crates/sim/src/lib.rs:125
- Non-test `.unwrap()`/`.expect()` panics: crates/sim/src/roads.rs:1184, crates/sim/src/roads.rs:1473, crates/sim/src/roads.rs:1961, crates/sim/src/sim.rs:1106, crates/sim/src/sim.rs:1196, crates/bridge/src/lib.rs:55, crates/bridge/src/lib.rs:87
- Dev-only GDExtension library paths (not re-read, file exists): godot/addons/city_sim/city_sim.gdextension
- `Roads::move_nodes` rebakes every segment (unverified whether only the moved ones now): crates/sim/src/roads.rs:1590, crates/sim/src/roads.rs:1637
- `Roads::delete_segment` rebuilds maps and orphans on every deletion: crates/sim/src/roads.rs:1544, crates/sim/src/roads.rs:1550
- Linear scan instead of spatial lookup in `nearest_road_node`: crates/sim/src/sim.rs:965
- Linear `position` lookups for household IDs: crates/sim/src/sim.rs:327, crates/sim/src/sim.rs:337, crates/sim/src/sim.rs:354, crates/sim/src/sim.rs:493
- Per-frame road mesh polling (bridge dedupes requests, but polling still runs each frame): godot/world/roads/road_renderer.gd:56
- Oversized files: crates/sim/src/roads.rs (3132 lines), crates/sim/src/terrain.rs (1877), crates/sim/src/sim.rs (1459)
- Duplicate name entries (intentional per roadmap): crates/sim/src/names.rs
- Git remote `sim_test` still points at the old repo name: .git/config

## Planned features still open

- Road mode should move to Alt+R (currently plain R): godot/tools/tool_manager.gd:19
- Household save cross-reference validation (no validator found): crates/sim/src/save.rs
- Road-system consolidation and curve-editing model (quadratic drag still provisional): crates/sim/src/roads.rs
- Sparse-ID and post-compaction regression tests beyond the spawn_civ_at_node case: crates/sim/src/sim.rs:1401
- Water flow direction (non-physics, for dams and sewage later): crates/sim/src/water.rs (unverified, no flow field checked)

## Not verified

- Stale open PR #82, missing CI workflows, roadmap.md SAVE_VERSION citation (actual is 24 at crates/sim/src/save.rs:11), and Tunables/CityBridge test gaps: unverified, no GitHub or test run checked.

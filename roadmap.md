# city_sim roadmap

Master roadmap for the city_sim project. Combines known issues, deferred
features, open design decisions, and a suggested order of work.

**Not a bug list.** Bugs currently being worked on belong in commit messages
or a task tracker, not here. This file is for "we thought about this, chose
not to do it yet, here's the context for when we come back."

Last substantial update: after the citizen road-following + sidewalk + inspect
+ debug-paths round. This document has since accumulated stale state; the
corrections below take precedence until the relevant sections are reconciled.

---
## NODES UPDATE
Straight mode: shows line from last_node to cursor. Exact path the segment will take.

Curve state 1: line A → cursor. That'll be the segment direction; the curve shape comes later.

Curve state 2: line B → cursor. Shows where ctrl_a will go.

Curve state 3: real Bézier preview from A to B with ctrl_a and cursor as ctrl_b. Exact shape of the curve that will be placed.

Snap: visible via the cursor marker turning green; the snapped node is underlined implicitly by the cursor sitting on top of the blue sphere.

Angle markers / degree labels: not implemented. Deferred to a later round — the current preview is enough to place roads confidently.
## Current-state corrections (2026-12-22)

The snapshot and some deferred/known-issue entries below are historical and
must not be treated as current implementation truth. Current corrections:

- Save format is version **17**, not version 16.
- Persistent road IDs and ID-to-storage lookup handling were implemented in PR #3. The old `ids == indices` decision and the matching deferred refactor are obsolete; continue auditing for missed call sites rather than planning the original refactor again.
- Road geometry currently includes straight, quadratic Bézier, and cubic Bézier support. Quadratic simple-drag editing exists but remains provisional and has known interaction/endpoint jank. Circular arcs are planned, not implemented.
- Automatic intersections have initial implementation/scaffolding, but intersection behavior is still work in progress. The target is a robust, fully modeled intersection system rather than treating shared nodes as finished intersections.
- Road types exist in the data model, but a useful editor workflow, procedural road generation, and surface texturing/materials remain unfinished.
- Road mode is moving to **Alt+R**; update all UI/input hints to match. It is intended to become a sub-tool under a future Build toolbar.
- The standard camera uses R/F for vertical focus movement. Avoid reusing those keys for editor modes.
- Terrain-aware world picking is a near-term foundation. `camera_rig.gd::pick_ground()` still uses a flat plane and is not suitable as the long-term editor picking solution.
- `spawn_civ_at_node` and its callers still need a persistent-ID audit; do not assume the PR #3 fix covered every boundary.
- Household save cross-reference validation is deferred until household work resumes. Simulation events remain intentionally disabled.

## Project state (snapshot)

**Architecture.** Rust holds three crates: `sim` (pure simulation, headless,
no Godot dependency), `runner` (console REPL around `sim`), `bridge`
(gdext class `CityBridge` exposed to Godot). Godot renders and handles input.
Save files are hand-built shards (not `Sim`'s serde derive). Default
`sim_events_enabled = 0` — movement only; growth/death/couple/EQ-drift are
behind the flag.

**Terrain.** Current baseline is a flat green world, 256×256 cells at 2.0 sim units per cell (512×512 m), rendered as 256 chunks of 16×16 cells each via `terrain.gd`. This is a prototype scale, not the intended map-size ceiling. The terrain roadmap targets 16×16 km as the first large-map scale, an eventual 80×80 km casual-mode maximum, and a developer-mode override beyond that. Large extents must use chunk residency/streaming and distance-based terrain LOD rather than allocating and rendering the entire map at the current sample density.
Editing API exists (`apply_edit`, `revert_source`, `reset_to_source`,
`has_edits`) with edit-source tagging (`PlayerBrush`, `RoadCarve`) for
revert-by-source. `chunk_revision: Vec<u32>` tracks per-chunk dirty state.
Not saved.

**Roads.** Nodes + segments (straight, quadratic Bézier, and cubic Bézier), save-owned
`RoadProfile` records with stable IDs, and `ElevationMode` (`Follow`, `Fixed`).
Profiles hold independently editable width, lane count, direction, speed limit,
surface key, sidewalk width, shoulder width, display name, and a decorative UI
category. The category does not constrain profile behavior. New saves start
with game-provided profile templates; existing saves retain their own profile
collection. Profile edits and segment assignments are saved with the city.
Lane geometry helpers (`lane_point`, `default_lane`, `nearest_lane`,
`distance_along`, `centerline_at`) and sidewalk helpers (`sidewalk_point`,
`sidewalk_side_for_direction`) use profile data. `find_path` is Dijkstra
with integer costs and respects one-way profiles. `terrain_requests`/
`sync_roads_terrain` seam in place for future carving. Rendered as ribbon
mesh via `roads.gd`; material selection remains follow-up work.

**Citizens.** Struct-of-arrays, deterministic hash-based randomness. Path
following implemented via `civ_route: Vec<CivRoute>` (route state transient —
not saved). Routes compute on target-arrival, sample sidewalks with Bézier
corner smoothing. Straight-line fallback when a citizen is off-road far from
nodes. `check_invariants()` catches column alignment and household
membership.

**Inspector / debug.** Click a citizen → HUD panel shows ID, name, gender,
native flag, EQ, aptitude. Route overlay (yellow line) recomputed every frame
while inspecting. Press `Esc` to deselect. `P` toggles neon debug lines
(orange traffic lanes, cyan sidewalks).

**HUD.** Sprinkle civs (random or at road nodes), save button.

**Save format.** Version 17. `meta.json` + `sites/` + `households/` +
`roads/` + `citizens/alive/<shard>/` + `citizens/dead/<shard>/`. Atomic swap
via `.tmp` → `.bak`. `load` validates column lengths, household CSR, sites
lengths. Terrain is not saved (reloads flat). Roads are saved (types, nodes,
segments); samples/tangents/adjacency/revision are `#[serde(skip)]` and
rebuilt on load.

---

## Known issues (from the original notes; verify against current source)

Ordered by original priority from the notes. Some may be addressed by
later rounds; check the code before assuming.

1. **O(n) scans everywhere.** `household_ids.iter().position`,
   `civ_ids.iter().position`, `household_eq_mean`, `add_member`/`remove_member`
   shifting every later start offset. `bulk_form_couples` calls
   `household_member_count` per citizen. Fine for hundreds, painful at tens
   of thousands. Fix: id→index map (must be maintained through `swap_remove`).
   Measure before optimising.

2. **`tick()` growth step uses early `return`.** Any system added after growth
   is skipped when growth isn't due. Fragile. Refactor into ordered
   sub-functions (`drift_eq`, `form_couples`, `deaths`, `growth`) before
   adding more tick systems.

3. **Whole citizen buffer rebuilt per tick.** Fresh `Vec` each time, no
   interpolation. Reuse buffers, upload only on change, interpolate between
   ticks using accumulator fraction (20 TPS looks steppy at 60+ fps). MultiMesh
   custom data for per-instance state (kind, etc.).

4. **Sim runs on main thread inside `_process`.** If ticks get heavy, move to
   a thread with double-buffered snapshots.

5. **Content hard-coded.** Sites (now empty by default, but the concept is
   placeholder), `EVENT_*` constants, name tables, road type defaults. If the
   goal is moddable declarative content, move sites, road types, and
   eventually names into data files loaded at startup.

6. **Dead citizens lose data.** `dead_civ_*` shards keep only id, eq,
   death_tick. Lose native_born, aptitude, base_eq, household, surname source.
   `InspectView` for the dead shows placeholders.

7. **`Sim` derives Serialize/Deserialize but save.rs doesn't use it.** The
   save code hand-builds shards. Either remove the derive from `Sim` (would
   need to keep `#[serde(skip)]` behaviour in shards) or make save use the
   derive. Cosmetic but a footgun — a new field on `Sim` requires three edits
   (derive, literal in `new_with_tunables`, literal in `save::load`).

8. **`sim_events_enabled` is `u32` used as bool.** Cosmetic.

9. **`loaded_path` in the bridge is now read** (by `save_world`), so this one
   is fixed. Kept here as historical context.

10. **Save files strict about version.** Every schema change needs a
    `SAVE_VERSION` bump. Author accepts this — no back-compat shims.

11. **Extension paths `res://../target/...` don't work in exported builds.**
    Fine during development, would need a fixup for release.

12. **`names.rs` duplicates and given-names-in-surname-list.** Intentional.
    Name table changes rename existing citizens (accepted).

13. **Floating-point determinism.** Sim uses f32 and `sqrt`. Deterministic on
    one machine/toolchain. Cross-platform lockstep would need a review.
    Terrain heights are integers (`u16`) specifically to keep sim-side terrain
    logic exact.

14. **Terrain and roads not fully saved.** Terrain not saved at all (flat
    default on load). Roads save types/nodes/segments but no intersection
    metadata, no terrain carving state. Carving re-applied via
    `sync_roads_terrain()` on load. See "Deferred" for the terrain-save shard
    design.

15. **Routes not saved.** `civ_route` is `#[serde(skip)]`. Loaded citizens
    start with empty routes; they recompute on next target-arrival. Fine for
    MVP. If routes become expensive or users expect persistence across save,
    add a route shard.

---

## Deferred features

Grouped by area. Pick whatever matches the current work.

### Road network — intersections

- **Automatic segment-segment intersections (Cities: Skylines 2 quality target).**
  Initial automatic intersection behavior exists, but the system remains WIP.
  The long-term target is robust line/curve intersection detection, topology
  updates, segment splitting that preserves road properties and curve shape,
  explicit intersection geometry, and polished rendering. Node snapping is
  not a substitute for a complete intersection system.

- **Manual node snapping (Cities Skylines 1 style)** — *implemented*.
  `road_editor.gd`: `N` key toggles; clicking within `NODE_SNAP_RADIUS` (8.0)
  of an existing road node reuses that node id. This is how intersections get
  made today.

- **Intersection editing (size, markings, turn lanes).** Currently "an
  intersection" is just two segments sharing a node. Future: an
  `Intersection` type with edges, angles, and properties; attached to a node.
  Editable in a UI panel.

- **Road ghost preview with angles.** While placing, show the segment being
  built as a translucent ghost that updates as the cursor moves, with an arc
  + degree label at the last placed node. Also shows where an intersection
  would form on the next click (circle at the snap node). Requires a
  "preview segment" in the bridge (or immediate geometry in the editor),
  live update in `_process`.

- **Angle snapping toggle.** Snap new segments to multiples of N° (15° or
  similar). Deferred until the ghost exists — snapping is hard to judge
  without visual feedback.

- **Grid snapping toggle.** No grid exists. When one is added, grid snap
  toggles are one `is_grid_snap_on` flag + quantize-the-click math.

### Road network — lanes, sidewalks, routing

- **Turn smoothing arc-length correction.** `sample_route` computes `cum_dist`
  as straight-line chords between samples. For cubic Bézier turns with 4
  samples the error is <5%, invisible. If turns get longer/wider, integrate
  arc length properly (parametric → arc-length reparameterization).

- **Neon debug line thickness.** Currently 1px lines via `PRIMITIVE_LINES` with
  high emission + `no_depth_test`. Swap to a MultiMesh of small quads or
  use `ImmediateMesh` with a slim box for thicker lines. Single-function
  change (`debug_paths.gd` → `_apply_lines`).

- **Per-civ lane vs sidewalk routing.** Currently all civs use sidewalk
  routing (`sidewalk_side_for_direction`). The lane helpers (`lane_point`,
  `default_lane`) exist but no citizen uses them. Future: `CivMode` column
  (`Walker`, `Driver`), branch in `sample_route` — walkers use sidewalks,
  drivers use traffic lanes with rightmost-lane default. No data model
  rewrite.

- **Sidewalk-only / vehicle-only road types.** `RoadType` could grow
  `allows_vehicles: bool` / `allows_pedestrians: bool`; `sample_route` filters
  edges accordingly. `find_path` may want mode filtering too.

- **Lane turn restrictions.** One-way streets, "no left turn", bus-only lanes.
  Both a road type property and a per-node/segment property. Not implemented
  at any level.

### Road network — types and editing

- **Road type workflow and procedural roads.** Road types exist in the data
  model and are serialized, but the editor still needs a useful type-selection
  workflow and the project needs procedural road construction. Coordinate
  road type properties with lanes, sidewalks, elevation, intersection geometry,
  and surface materials.

- **Road deletion.** Requires segment/node stable IDs. Currently `id ==
  vector index`, fine for append-only but breaks on removal. Refactor:
  `HashMap<u32, usize>` lookup, adjacency rebuild on delete, revert any
  `EditSource::RoadCarve(seg_id)` edits via `terrain.revert_source(...)`.

- **Node drag-to-move.** Change `nodes[i].pos`, call `roads.rebake_all()`,
  re-apply `sync_roads_terrain` for terrain carves on attached segments.
  Adjacency unaffected. Straightforward once deletion/stable IDs exist.

### Road network — elevation

- **Bridge / Tunnel elevation modes.** `ElevationMode::Bridge { clearance }`
  and `ElevationMode::Tunnel { depth }`. Currently only `Follow` and `Fixed`.
  Need their own `height_at_distance` behaviour and real `terrain_requests`
  (abutment footings, tunnel cuts). Seam exists: `sim.sync_roads_terrain()`
  calls `terrain_requests`, applies via `apply_edit(EditSource::RoadCarve
  (seg_id), &cells)`, reverts on delete. Adding variants is ~30 lines of match
  arms + a `terrain_requests` body per variant.

- **Terrain carving.** `EditSource::RoadCarve(seg_id)` exists in the terrain
  edit API; `sync_roads_terrain` reverts and re-applies. No road type
  currently emits `TerrainRequest`s. Real carving lands with Bridge/Tunnel.

### Terrain — editing

- **Terrain brush tool.** Raise/lower cells with radius; drag to sculpt.
  Needs: bridge `apply_edit_terrain(source_id, cells)` function, Godot-side
  brush (cursor, size, strength, raise/lower toggle, undo stack in editor).
  Infrastructure exists: `terrain.apply_edit(EditSource, cells)`,
  `revert_source`, `has_edits`, `reset_to_source`.

- **Terrain chunk-revision selective rebuild.** `terrain.gd` currently
  rebuilds all 256 chunks on any revision change. `Terrain::chunk_revision`
  exists — the renderer can compare per-chunk counters and rebuild only
  changed chunks. Needed when brushes make edits frequent.

- **Reset terrain to source.** `reset_to_source()` exists; needs a UI button
  and a bridge call.

### Terrain — save and source

- **Terrain save shard.** Terrain is not saved (`default_world()` on load).
  Two choices:
  - **Delta form:** save `TerrainSource` name + parameter + `edits: Vec
    <TerrainEditBatch>`. Rebuild = apply source then replay edits. Small.
  - **Full state:** save `heights: Vec<u16>` + `edits` verbatim. Larger but
    simple.
  Recommended: delta form. `TerrainSource` and `TerrainEditBatch` are
  `Serialize`. A `terrain/data.json` shard with `{source, edits}` plus a
  reconstruction path (`reset_to_source` then replay edits) is ~30 lines.
  Bump `SAVE_VERSION`.

- **Terrain heightmap file loading.** `TerrainSource::Heightmap { data:
  Vec<u16>, cols, rows }` variant. Load once, rebuild `heights` from it.
  No edit API change.

### Terrain — large-world scale

- **Large playable maps.** The current 512×512 m terrain is only a prototype baseline. The first serious target is 16×16 km; the eventual casual-mode maximum is 80×80 km, with developer mode permitted to exceed that limit. These are world extents, not fully resident high-resolution grids.
- **Scalable terrain representation.** A uniform dense heightfield at current spacing is not viable at those extents. Use stable world/chunk coordinates, bounded active residency, chunk streaming, and distance-based LOD with high detail near the active area and coarser far-field coverage. Keep simulation/world coordinates independent of which chunks are loaded.
- **Scale validation.** Measure generation, streaming, memory, LOD transitions, terrain edits, save/load, and camera traversal at 16 km; establish a tested path toward 80 km and separately stress-test developer-mode overrides. Do not mark a size supported based only on successful map allocation.

### Terrain — rendering

- **LOD / chunk visibility culling.** All 256 chunks always drawn. For
  high-res terrain, distance-based LOD and frustum culling. Not needed at
  current scale.

- **Terrain normals from smoothed heights.** `vertex_normal` uses one-sided
  differences at edges (fine for flat terrain). For elevation, edge normals
  from actual neighbours are more accurate. Improvement, not bug.

- **Terrain textures / materials.** Currently a single flat green
  `StandardMaterial3D`. Future: layered materials by height/slope, splatmaps,
  UV-based textures. Needs UVs (`uvs` field exists but unused).

### Citizens — pathfinding and movement

- **Dynamic re-route on road change.** `civ_route` is computed once per
  arrival. If a road is added/removed/moved, routes go stale until the
  citizen finishes. Future: bump `roads.revision` on the citizen and
  re-route when it differs. One field + check.

- **Pathfinding perf.** Current `find_path` is Dijkstra on the full graph.
  A* with straight-line heuristic and node-id tie-breaks is the standard
  upgrade. Signature unchanged.

- **Pathfinding costs.** Currently base length × speed penalty + height delta.
  Should include: terrain slope (via `raw_slope_at`), road type speed,
  turn costs (slow at intersections), one-way constraints. `segment_cost` is
  the seam — enrich it without changing `find_path`.

### Citizens — inspection and UI

- **Civ inspect tool** — *implemented*. Click citizen → `inspect_civ` bridge
  → HUD panel with ID / name / gender / native / EQ / aptitude; route
  overlay in yellow; Esc to deselect.

- **Inspect shows household / partner / children.** `find_by_id` returns
  `InspectView` which omits household members. Extend to include partner
  name (household of 2) and household size. Small.

- **Civ overlay stats in world.** Above each citizen, tiny text labels for
  ID / EQ. Requires `Label3D` per citizen or a `MultiMesh` of billboards.
  Deferred — click-to-inspect is enough for now.

- **Civ search / goto.** HUD search box: enter ID, camera jumps to citizen.
  Useful when population is large.

### Citizens — spawning

- **Spawn points concept.** A `Vec<[f32; 2]>` of named positions where new
  citizens arrive (road endpoints, building doors, map entries). Built and
  saved as a tiny shard. Or derived from the road graph (the two road nodes
  nearest the map edges) — no save needed. Deferred until buildings or an
  arrival system needs it.

- **`spawn_civ_at_node(node_idx, is_native)`** — *implemented*.
  `bridge.spawn_civs_at_road(n)` picks a random road node and spawns there.

- **`spawn_civ_at(pos, is_native)`** — pass an arbitrary position from
  Godot. Trivial wrapper on `spawn_civ` + one field set. Add when a caller
  needs it (building spawns, click-to-place, etc.).

- **`spawn_civ_at_nearest_point(pos, is_native)`** — spawn at the closest
  road node to a given position. Building system will want this.

### Sim architecture (from original known issues)

- O(n) scans everywhere → id→index maps
- `tick()` early return → sub-functions
- Whole citizen buffer per tick → reuse buffers, interpolate
- Sim on main thread
- Content hard-coded
- Dead citizens lose data
- `Sim` serde derive mismatch with save.rs
- `sim_events_enabled` u32-as-bool
- Save version strictness (accepted)
- `res://../` paths for exports
- Floating-point determinism

### Godot UX

- **Ghost preview** (see Road network above).

- **Angle markers.** Small arc + degree label at the last placed node.

- **Save button** — *implemented*. Extension: autosave on quit, periodic
  autosave, "save as" with a path dialog.

- **UI scale / font.** Current HUD is default Godot style. When the UI gets
  more elements, a proper theme resource.

- **3D orbit camera around cursor.** `camera_rig.gd` currently has pan /
  rotate / zoom but no pivot-around-cursor orbit. Standard improvement.

- **Hotkey legend on screen.** Small text overlay listing current keybinds
  (including Alt+R for Road mode and the road sub-tools). Keep it synchronized
  with the actual input handlers.

- **Selection highlight on citizen.** Currently clicked citizen is only
  indicated by the yellow route overlay. Future: outline or scale-up of the
  box, or a floating marker.

---

## Open design decisions

Settle before writing the matching code.

| Decision | Current placeholder | Notes |
|---|---|---|
| Units / scale | current prototype: 2.0 m cells, 256×256 cells (512×512 m); roadmap target: 16×16 km first, 80×80 km casual maximum, developer override beyond | Define scalable sample density, chunk residency, and LOD; do not assume a dense uniform grid |
| Height resolution | `HEIGHT_UNIT = 0.05` (u16, max ~3276 units) | |
| Terrain source | `TerrainSource::Flat { level: 0 }` | plan: 16-bit grayscale heightmap file |
| Terrain in saves | not saved | static → save name/hash; sculpted → save deltas |
| Terrain layers | elevation only | water level, buildable flag from slope (cheap adds) |
| Road shape | straight + cubic Bézier | curve variant `CurveType` extensible (Arc, Clothoid) |
| Road curve control | two world-pos control points | optional next: offsets relative to endpoints |
| Placement rules | node snapping (N key) | free vs grid vs angle, one-way vs two-way, max slope |
| Road ids | persistent IDs with lookup maps | Audit remaining ID/index assumptions; core refactor landed in PR #3 |
| Road carving | not implemented | `EditSource::RoadCarve(seg_id)` seam ready |
| Pathfinding costs | length × speed + height | add slope, turn costs, one-way |
| Citizen mode | Walker only (sidewalk) | add `Driver` when vehicles land |
| Route persistence | not saved | recompute on load / road change |
| Events default | `sim_events_enabled = 0` | flip when population UI and buffers are ready |
| Save version policy | bump freely in dev | no back-compat shims |
| Multi-crate boundaries | sim / runner / bridge | bridge is thin; sim headless; console is first-class |
| Randomness | `stable_random(id, event, seed)` | stateless, deterministic; every decision has an `EVENT_*` |
| Time step | fixed 20 TPS | one `Sim::tick()` = 1/20 s sim time |

---

## Suggested order of work

Roughly in order of "unblocks the most / smallest first", not strict. Each
item is one self-contained round.

1. **Terrain editing** — brush tool in Godot; bridge exposes `apply_edit`
   with `PlayerBrush` source. Unblocks terrain save decisions, unblocks
   Bridge/Tunnel visual sense.

2. **Terrain save shard** — decide static vs delta (delta recommended), add
   `terrain/data.json`, bump `SAVE_VERSION`. Then editing survives reload.

3. **Bridge / Tunnel elevation modes** — new `ElevationMode` variants,
   `terrain_requests` returning carve cells, `height_at_distance` arms.
   `sync_roads_terrain` already calls through.

4. **Automatic intersections** (Cities 2 style) — segment-segment math,
   splitting, node creation. Nice-to-have upgrade from node snapping.

5. **Road ghost preview + angle markers** — UX improvement for placement.
   Also introduces the "preview segment" infrastructure that future tools
   (buildings, terrain brush) will reuse.

6. **Per-civ lane vs sidewalk mode** — `CivMode` column, branch in
   `sample_route`. Turns lanes into real traffic once vehicles exist.

7. **Building system** — `Site` becomes a real building type with properties
   (workers, residents, production). Spawn points derive from buildings.
   Long-horizon item; most of the above lands before it.

8. **Events re-enable** — flip `sim_events_enabled` in the Godot default
   config, once the citizen buffer resize path is verified. Growth, death,
   couple all work but need testing in the live view.

9. **Sim architecture refactors** — O(n) scans, tick sub-functions, buffer
   reuse, thread the sim if needed. Do these when performance or code clarity
   becomes the bottleneck, not before.

---

## Working practices (paid off so far)

- **Console-first features with unit tests.** The runner proves the sim works
  before the bridge touches it. Godot is a viewer, not a test harness.

- **`check_invariants()` in tests after every new system.** Catches column
  desync (B1), missing fields, wrong-length parallel arrays. Call after every
  few hundred ticks in long-running tests.

- **Use git.** Commit before big edits (the first Node→Site rename attempt
  left half-changed files).

- **Renames: one definition at a time.** Let `cargo build` list every spot.
  Avoid global find/replace for "node" (Godot's own `Node`, `RoadNode`,
  `get_node_or_null` all legitimately contain "node").

- **Save version bumps freely in dev.** Every schema change, bump. No
  migrations. Old saves are recreated.

- **Rebuild the bridge + full Godot restart for every bridge edit.**
  `reloadable = true` is not auto-reload. A failed `cargo build` leaves the
  old DLL — Godot loads it and only fails at new function calls. Silent trap.

- **When sharing code with the assistant, plain text/markdown works.** PDF
  export has failed before.

- **Events disabled by default is intentional.** Don't flip without planning;
  growth/death changes the citizen buffer size and needs `cubes.gd` resize
  (done) and general stress-testing.

---

## Notes on this document

Grow this file as new deferrals accumulate. Keep "Known issues" for things
that are actually wrong (they'll get fixed) and "Deferred features" for
things that were intentionally skipped (they'll get built). If something is
half-built but currently disabled, it goes in "Deferred" with a note that
the scaffolding exists.

Not covered here:
- API signatures — see the source.
- Save format field-by-field — see `save.rs`.
- Column layouts — see `sim.rs` `struct Sim`.
- Godot scene tree — see `main.tscn`.

For a deep dive, read `crates/sim/src/sim.rs` (core), `save.rs` (persistence),
`roads.rs` (geometry), `terrain.rs` (chunk/editing), and `bridge/src/lib.rs`
(the Godot boundary).


(yes ik this is ai to be replaced)

## Road markings and material follow-up (2026-12-23)

The current road renderer now has a separate batched marking overlay. The first visible marking is a dashed carriageway center divider; it follows baked segment geometry and is kept independent of the asphalt texture. Side lines are a disabled option, while crosswalk and lane-arrow polygon generators are present but intentionally unplaced until the intersection model can supply explicit positions and directions.

Asphalt and concrete share the stochastic anti-tiling shader. Concrete is tuned separately toward a lighter, less brown neutral grey. The marking overlay reuses asphalt albedo/ORM maps with a muted paint tint. A dormant grayscale shader mask is reserved for future cracks, patches, and edge wear.

Next road-rendering feature gate: proper intersection geometry/topology, then activate intersection-owned crosswalks, stop bars, and turn arrows. Do not add crosswalks or arrows by guessing at segment endpoints.

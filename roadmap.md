# city_sim roadmap

Master roadmap for the city_sim project. Combines known issues, deferred
features, open design decisions, and a suggested order of work.

**Not a bug list.** Bugs currently being worked on belong in commit messages
or a task tracker, not here. This file is for "we thought about this, chose
not to do it yet, here's the context for when we come back."

Last source reconciliation: 2026-12-30. This roadmap is an implementation
plan, not a record of superseded feature requests. Verify source state before
reopening a completed item.

---
## Road placement (current)

Road placement supports straight, quadratic, cubic, and circular-arc previews,
node/road/angle/grid/distance/trajectory snaps, and selected curve handles.
Preview aids include projected trajectory rays and their intersection marker,
intersection previews, spacing guides, a translucent profile-width road ghost,
and a camera-facing measurement label. The label reports path length and
bearing; circular-arc placement also reports radius and diameter. A separate
angle-protractor graphic remains deferred.

## Current-state corrections (2026-12-30)

The snapshot and some deferred/known-issue entries below are historical and
must not be treated as current implementation truth. Current corrections:

- The save writer emits version **21**. The loader accepts versions 17-21; only version 18 needs the legacy road-width migration. Version 21 saves terrain source metadata and edit batches.
- Persistent road IDs and ID-to-storage lookup are implemented. Road and node deletion, orphan cleanup, and node movement are also implemented; do not schedule the old index-ID refactor or basic delete/move work again.
- Road geometry includes straight, quadratic Bézier, cubic Bézier, and circular-arc support. Simple drag and selected-handle workflows exist; interaction polish can still be improved.
- Automatic intersections have initial implementation/scaffolding, but intersection behavior is still work in progress. The target is a robust, fully modeled intersection system rather than treating shared nodes as finished intersections.
- Road profiles can be selected, edited, saved, and assigned in the editor; procedural road generation and a complete intersection-editing model remain unfinished.
- Road mode is **Alt+R**. Angle, grid, distance, trajectory, parent-tangent, and curve-tangent assists are implemented; their settings and preview aids are available in the editor panel.
- The standard camera uses R/F for vertical focus movement. Avoid reusing those keys for editor modes.
- `camera_rig.gd::pick_ground()` raycasts against the rendered terrain triangles through the bridge; the former flat-plane picker is obsolete.
- `spawn_civ_at_node` resolves persistent node IDs and has tests for compaction and invalid IDs.
- Terrain rendering already compares per-chunk revisions and only fetches/rebuilds changed chunks. Distance-based LOD index buffers are used; chunk visibility culling and streaming remain future work.
- Terrain brush mode is enabled with raise, lower, smooth, and stroke-start flatten tools; radius and strength are metre-based, cursor readouts show elevation/slope, Ctrl+Z undoes a stroke, and dirty chunk uploads are bounded to four per frame. Terrain LOD edge strips retain shared boundary vertices.
- The default working map is now 1.024 km square at 2 m sample spacing, split into 64 m terrain chunks. This is a practical sculpting/profiling map, not the final scale.
- Terrain source is still flat-only; heightmap import, reusable map packages, terrain texturing, redo, and road grading/carving remain unfinished. Follow-elevation roads conform to terrain; terrain edits invalidate only road chunks whose sampled terrain regions changed, after a brush stroke ends. Roads do not yet carve terrain.
- SunField remains a disabled legacy experiment. It is not part of the production terrain renderer and should not be revived as a terrain feature without a separate, testable design.
- Household save cross-reference validation is deferred until household work resumes. Simulation events remain intentionally disabled.

## Project state (snapshot)

**Architecture.** Rust holds three crates: `sim` (pure simulation, headless,
no Godot dependency), `runner` (console REPL around `sim`), `bridge`
(gdext class `CityBridge` exposed to Godot). Godot renders and handles input.
Save files are hand-built shards (not `Sim`'s serde derive). Default
`sim_events_enabled = 0` — movement only; growth/death/couple/EQ-drift are
behind the flag.

**Terrain.** The working map is flat, 512×512 cells at 2 m per cell
(1.024×1.024 km), rendered in 256 64 m chunks. Rust owns quantized 5 cm
heights, localized edit history, per-chunk revisions, and stitched 2×/4× LOD
indices; Godot queues only dirty chunks and uploads at most four per frame.
Raise/lower, smooth, and stroke-start flatten brushes operate in metres;
the preview reports radius, elevation, and slope. Strokes can be undone in
the current session. Version 21 saves the terrain source and edit batches;
older saves load the flat default. The only source is currently flat.
The eventual world footprint is up to 100×100 km, not a dense 2 m heightfield:
large maps require tiled source data, active chunk residency, far-field LOD,
and explicit memory/render budgets before the supported extent is increased.

**Roads.** Nodes + segments (straight, quadratic Bézier, cubic Bézier, and circular arc), save-owned
`RoadProfile` records with stable IDs, and `ElevationMode` (`Follow`, `Fixed`).
Profiles hold independently editable width, lane count, direction, speed limit,
surface key, sidewalk width, shoulder width, display name, and a decorative UI
category. The category does not constrain profile behavior. New saves start
with game-provided profile templates; existing saves retain their own profile
collection. Profile edits and segment assignments are saved with the city.
Roads support straight, quadratic, cubic, and circular-arc geometry. Lane
geometry helpers (`lane_point`, `default_lane`, `nearest_lane`,
`distance_along`, `centerline_at`) and sidewalk helpers (`sidewalk_point`,
`sidewalk_side_for_direction`) use profile data. `find_path` is Dijkstra
with integer costs and respects one-way profiles. `terrain_requests`/
`sync_roads_terrain` seam in place for future carving. Godot renders
revision-aware spatial road chunks using shared asphalt, concrete, and marking
materials; changed chunks are built on a worker and uploaded over multiple
frames.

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

**Save format.** Version 21. `meta.json` + `sites/` + `households/` +
`roads/` + `terrain/` + `citizens/alive/<shard>/` + `citizens/dead/<shard>/`. Atomic swap
via `.tmp` → `.bak`. `load` validates column lengths, household CSR, sites
lengths. Terrain source and edit batches are saved in v21. Roads are saved
(types, nodes, segments); samples/tangents/adjacency/revision are
`#[serde(skip)]` and rebuilt on load.

---

## Known issues (legacy inventory; verify against current source)

This inventory predates recent work and is not an authoritative current bug
list. Terrain and road items below are reconciled where known; validate the
remaining items against current source before scheduling them.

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

14. **Terrain and roads not fully saved.** Terrain source and edit batches are
    saved in v21. Reusable map packages/imported heightmaps and road-carving
    state are not implemented. Roads still lack explicit intersection
    metadata.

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
  `road_editor.gd`: `Alt+N` toggles; clicking within `NODE_SNAP_RADIUS` (8.0)
  of an existing road node reuses that node id. This is how intersections get
  made today.

- **Intersection editing (size, markings, turn lanes).** Currently "an
  intersection" is just two segments sharing a node. Future: an
  `Intersection` type with edges, angles, and properties; attached to a node.
  Editable in a UI panel.

- **Road ghost and intersection previews** — *implemented*. Road placement
  renders a translucent profile-width preview and previews detected
  intersections. A separate angle-protractor graphic is still deferred.

- **Angle snapping toggle** — *implemented*. Supports configurable increments
  and parent-relative references.

- **Grid snapping and block-spacing guides** — *implemented*. Placement-grid
  snapping and hover spacing guides are independent options.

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

- **Procedural roads and intersection-owned profile overrides.** Profile
  selection/editing/assignment and the material catalogue exist. Procedural
  road construction and a complete intersection-editing model remain future
  work.

- **Road deletion** — *implemented*. Stable IDs, adjacency/index updates,
  and orphan cleanup are in the current path. Actual road terrain carving
  remains deferred.

- **Node drag-to-move** — *implemented*. Rust updates connected curve controls
  and rebakes geometry; the editor exposes node movement in Select mode.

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

- **Advanced sculpting tools.** Raise, lower, smooth, and flatten are
  implemented. Continue with adjustable falloff/brush profiles, explicit
  elevation targets, grade-to-slope, terrace/plateau, volume-aware smoothing,
  redo, and a bounded undo history. Keep world-metre readouts and visible
  radius/elevation/slope feedback; make precision operations optional rather
  than forcing a rigid building grid.

- **Terrain chunk-revision selective rebuild** — *implemented*. After a terrain
  revision changes, `terrain.gd` compares per-chunk counters and requests mesh
  data only for changed chunks. Dirty chunk IDs avoid scanning the whole map;
  mesh uploads are budgeted per frame. Each coarse LOD retains all shared edge
  vertices to avoid cracks. Neighbor-aware LOD transition quality still needs
  visual validation on uneven terrain.

- **Reset terrain to source.** `reset_to_source()` exists; needs a UI button
  and a bridge call.

### Terrain — save and source

- **Reusable map packages and heightmap import.** City saves currently contain
  the terrain source descriptor and edit batches. Add a separate reusable map
  asset with a versioned manifest, dimensions, horizontal/vertical scale,
  world origin, nodata handling, and content hash. Import tiled 16-bit
  heightmaps first; validate dimensions and units before allocating. City
  saves should reference the map asset and store only city-specific edits,
  with an explicit embed/copy option so a save cannot silently lose its map.

- **Terrain heightmap file loading.** `TerrainSource::Heightmap { data:
  Vec<u16>, cols, rows }` variant. Load once, rebuild `heights` from it.
  No edit API change.

### Terrain — large-world scale

- **100×100 km world footprint.** This is the long-term maximum map extent, not a promise that the whole map is resident at high resolution. The 1.024 km working map is the current sculpting slice; profile a 2×2 km test before selecting the next resident-map size.
- **Scalable terrain representation.** A uniform dense heightfield at current 2 m spacing is not viable at 100 km. Use stable world/chunk coordinates, tiled source data, bounded active residency, streaming, and a quadtree or equivalent distance LOD with high detail near the active area and coarser far-field coverage. Keep simulation coordinates independent of loaded chunks.
- **Scale validation gates.** Measure memory, startup, camera traversal, edits, road updates, texture transitions, and save/load at each map-size step. A 100 km map is not supported until the streaming/LOD path is visually crack-free and remains within measured CPU, GPU, and memory budgets.

### Terrain — rendering

- **Terrain streaming and visibility culling.** Frustum culling is supplied by
  chunk mesh instances; the renderer still creates every chunk in the current
  resident map. Add map-tile streaming and far-field coverage before growing
  beyond the profiled working-map scale.

- **Terrain normals from smoothed heights.** `vertex_normal` uses one-sided
  differences at edges (fine for flat terrain). For elevation, edge normals
  from actual neighbours are more accurate. Improvement, not bug.

- **Terrain textures / materials.** Currently a flat green `StandardMaterial3D`.
  UVs now use world metres and remain continuous across chunks. Plan
  world-space, scale-stable layers blended by height and slope, with optional
  user paint/splat data and a restrained transition/wear model; avoid map-wide
  normalized UVs that stretch as map dimensions change.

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
| Units / scale | working map: 2.0 m cells, 512×512 cells (1.024×1.024 km); long-term footprint: up to 100×100 km | Expand only with measured chunk residency, texture and LOD budgets; never allocate a uniform 2 m grid over the full footprint |
| Height resolution | `HEIGHT_UNIT = 0.05` (u16, max ~3276 units) | |
| Terrain source | `TerrainSource::Flat { level: 0 }` | Add tiled 16-bit heightmap sources with explicit horizontal/vertical scale and nodata rules |
| Terrain in saves | source descriptor + edit batches in v21 city saves | Reusable map package separate from city-specific sculpt deltas |
| Terrain layers | elevation only | water level, buildable flag from slope (cheap adds) |
| Road shape | straight + cubic Bézier | curve variant `CurveType` extensible (Arc, Clothoid) |
| Road curve control | two world-pos control points | optional next: offsets relative to endpoints |
| Placement rules | node/road snaps plus configurable angle, grid, distance, trajectory, tangent, and curve assists | profile direction is configurable; maximum-grade constraints and elevation-aware placement remain open |
| Road ids | persistent IDs with lookup maps | Audit remaining ID/index assumptions; core refactor landed in PR #3 |
| Road/terrain contract | Follow roads conform to terrain; fixed roads do not | Add grade limits, automatic cut/fill, shoulder/curb continuity, and reversible road-owned terrain edits |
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

1. **Terrain material prototype.** Add a small, license-compatible material
   set; test world-space scale, height/slope transitions, chunk seams, and
   cost before adding paint layers or many texture samples.

2. **Road grading and carving.** Define the Follow/Fixed/grade-limited contract,
   reversible road-owned terrain edits, and cut/fill limits. Keep terrain
   edits localized and preserve different-profile junction behavior.

3. **Sculpting precision and history.** Add redo and grade/terrace tools,
   improve undo bounds, and validate brush behavior on uneven/partial chunks.

4. **Reusable maps and import.** Define a versioned tiled heightmap package,
   explicit metre scales, nodata rules, save references, and a tested import
   path. Keep city-specific edits distinct from source map data.

5. **Scale gates and streaming.** Profile a 2×2 km map, then larger staged
   footprints. Implement tile residency and far-field LOD before claiming
   support beyond the measured resident-map budget; 100×100 km remains the
   long-term extent.

6. **Road intersection topology.** Improve segment splitting and junction
   generation as a separate road milestone; retain the existing profiles,
   placement aids, previews, and debug paths.

7. **Vehicles/buildings and simulation priorities.** Build on actual gameplay
   requirements; defer lane simulation, buildings, and sim threading until
   measurements and feature dependencies justify them.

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

- **Save version bumps freely in dev.** Every schema change, bump and preserve
  tested loaders for supported versions; do not imply that old saves are
  recreated unless the loader actually rejects them.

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

## Road markings and material follow-up (2026-12-29)

The road renderer has separate batched white and yellow marking surfaces. Road
profiles control center, lane, and edge lines. Bend approach markings are
trimmed to their mouths: solid edge lines follow sampled junction road-return
boundaries, while dashed center/lane markings retain phase across curved
connectors. Crosswalk and lane-arrow generators remain unplaced until the
intersection model supplies explicit positions and directions.

Asphalt and concrete share the stochastic anti-tiling shader. Concrete is tuned
separately toward a lighter neutral grey. Marking paint reuses stochastic
asphalt albedo for restrained grain; its shader path skips asphalt ORM and
normal-map samples and uses nonmetallic, high-roughness output. A dormant
grayscale shader mask is reserved for future cracks, patches, and edge wear.

Next road-rendering feature gate: proper intersection geometry/topology, then activate intersection-owned crosswalks, stop bars, and turn arrows. Do not add crosswalks or arrows by guessing at segment endpoints.

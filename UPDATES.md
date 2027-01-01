## 0.05-26-Overhaul-Beta — First beta of the overhaul (branch `overhaul`, local only)

**Status: first beta; full `tools/dev.sh test` passes; release export built at `target/export/CitySim.exe`.**

- Trees: tree tool with single placement, brush and weighted species mix. Right-click removes natural or planted trees. Undo works. Save version 26 (`forest/data.json`).
- Water: rivers, creeks and canals tool (save version 25 holds the rivers). Lakes and rivers cannot be edited after placing.
- Roads: junction markings (stop lines, crosswalks, turn arrows), right-hand traffic and lane direction fix, road cost fix.
- UI: title, new city, load and settings screens; left tool rail; fits smaller windows; larger captions; refusal reasons shown.
- Fixes: "Exit to menu" asks first when there are unsaved changes; undo and redo in Select; PgUp tilt; recovery after an interrupted save; load errors shown; bulldoze junctions, lakes and rivers; ground cover felled with trees.
- Views on High, RX 580, 1080p: 73-205 fps, no holes or seams seen; fly-through 120 fps average, p99 24.3 ms.
- Credits: OpenStreetMap (roads, river splines), USGS, NOAA, ESA WorldCover, Meta/WRI canopy height.
- Export: ship the whole `target/export` folder (about 790 MB). Saves go to `saves/` beside the exe.
- Open items and known gaps: [docs/HANDOVER.md](docs/HANDOVER.md).

## 0.04-25-TerrainOverhaul-PreAlpha — Terrain, water, roads and UI overhaul (branch `overhaul`)

**Status: committed on the branch; not fully validated.**

- Terrain and map: larger map from lidar, clipmap terrain, new ground materials, sun, sky and haze.
- Water, vegetation and graphics: lake tool, shore and underwater effects, forest and canopy light, High preset at 13.4 ms.
- Roads: elevation and bridges, grade limits, underpasses refused, curve handles, extension guides, clipping and deck fixes.
- UI: left tool rail, blurred glass panels, figures box, undo/redo, photo camera, overlay view fixes, autosave.
- Numeric save-format version was not changed by this entry.
- Not validated: the full test run predates much of this work (`tool_cost_test` and `layout_test` failures recorded); new bridge supports not checked by picture; export not done; 12-view visual and performance check not done.

## [PR #126: Physical sidewalk joints and curb sizing](https://github.com/waffle58/city_sim/pull/126)

**Status: implementation in progress; validation pending.**

- Add fixed-distance transverse placeholder joints to straight and curved sidewalk surfaces, with joints spanning the local sidewalk cross-section.
- Add a continuous longitudinal placeholder joint along the curb/sidewalk boundary on straight roads and intersection returns.
- Keep joint geometry separate from sidewalk UVs so placeholder cracks can later be replaced with normal-map detail.
- Clamp curb miter expansion at tight bends to prevent visible curb widening around the apex.
- Preserve existing marking profile semantics; continuous marking joins remain a separate follow-up where per-segment endpoints still expose seams.

## [PR #125: Road marking phase and junction surface tiling](https://github.com/waffle58/city_sim/pull/125)

**Status: implementation in progress; validation pending.**

- Anchor dashed marking intervals to accumulated distance along compatible connected road segments, including reversed segment orientation, so joins do not restart dash spacing.
- Preserve explicit profile semantics for solid, double, dashed, and absent center/lane markings.
- Increase junction return sampling and curb profile resolution; use fixed physical-distance UV progression rather than stretching the whole sidewalk/curb return between endpoint coordinates.
- Increase straight curb longitudinal/profile tessellation to reduce close-range faceting while retaining the rounded profile.

## [PR #124: Shallow road joins and junction surface continuity](https://github.com/waffle58/city_sim/pull/124)

**Status: merged; user visual check passed.**

- Lower the near-straight two-arm bend cutoff from 5 degrees to 0.25 degrees so shallow but visible changes in direction receive a shared patch instead of leaving a wedge-shaped seam. Exact and near-exact straight joins remain ordinary continuous roads.
- Preserve edge and lane marking geometry through this shallow two-arm bend class; branch intersections continue to use the existing trimmed marking behavior.
- Give curved junction sidewalks and rounded curb geometry curve-following metric UVs. Interpolate both along-path phase and across-surface coordinates between the actual approach-side UVs at each end, replacing diagonal world-XZ projection while retaining the existing high-resolution rounded curb profile.
- Preserve dashed marking phase relative to each segment origin and omit dash intervals clipped by the visible geometry range; never emit tiny partial dash fragments at junction mouths.
- Add focused regression tests for shallow-bend threshold behavior, bend classification, and clipped/full dash intervals.
- Human-readable version: `0.04-22-124-RoadJoinTextureFixes-PreAlpha`. Numeric save-format version is unchanged.
- Still required: `cargo test --workspace`, bridge/GDExtension build, Godot 4.7.2 parse/runtime, and visual inspection of shallow joins, markings, curb texture orientation, sidewalk texture continuity, and ordinary intersections.

## 0.04-21-MasterFollowup-PreAlpha — Track intermittent road chunk visibility report

- Recorded a one-off case where the first auto-intersection left part of an existing road mesh invisible even though debug lines remained; editing the affected section restored it.
- The issue could not be reproduced in later intersections. Deferred investigation until recurrence or renderer stress testing; likely areas to inspect include chunk invalidation/ownership, asynchronous result ordering, and mesh replacement.
- No runtime behavior changed. Numeric save-format version remains unchanged.

## 0.04-20-123-PreAlpha — Restore full-length road spatial-index coverage

- Index straight and curved road segments along their full baked polyline, inserting intermediate spatial samples at no more than 8 m spacing. Straight roads remain represented by their original two geometry samples.
- Expand segment candidate queries by half the index spacing and sample proposed straight paths at the same interval, so closest-road snapping, ray picking, crossing detection, and collinear-overlap checks cannot miss long straight geometry.
- Add regressions for snapping to and auto-intersecting the middle of a 200 m straight road, plus node lookup across spatial-cell boundaries.
- Validation: source changes and regression tests added; Cargo tests/build and Godot runtime checks remain pending.

## 0.04-19-GodotFix-PreAlpha — Restore road chunk upload limit constant

- Declared `MAX_CHUNK_UPLOADS_PER_FRAME` in `godot/roads.gd` with a value of `2`, matching the incremental renderer's documented per-frame upload/removal budget.
- This restores the missing GDScript symbol used by `_process_pending_chunk_uploads()`; it does not alter chunk scheduling or worker behavior.
- Validation: source-level declaration/reference check only. Godot parsing and runtime loading remain pending user verification.

## 0.04-18-BridgeFix-PreAlpha — Fix curb-strip UV type mismatch

- Renamed the curb surface's lateral direction vector to `lateral_dir`, preventing it from shadowing the scalar lateral offset used as the second UV coordinate.
- Preserved the curb normal calculation and UV mapping intent: longitudinal UV remains road distance, and lateral UV remains the scalar cross-section offset.
- Validation: source-level type path reviewed against the compiler diagnostic; Cargo build and tests remain pending user execution.

## 0.04-17-MasterFix-PreAlpha — Restore spatial-index module declarations

- Moved `SpatialBuckets`, its implementation, the 32 m cell-size constant, and `stale_spatial_revision()` out of `impl Roads` and into module scope.
- Preserved the spatial-bucket data structure, cell calculations, candidate ordering, and query behavior; this is a Rust scope/compilation correction only.
- Corrected the merged #122 source that failed to compile because Rust does not permit a struct or free-standing implementation inside an inherent `impl` block.
- Validation: source structure reviewed against the compiler diagnostic; Cargo build and tests have not yet been run in this environment.

# Project Updates

## 0.04-16-122-PreAlpha — Road query indexing and curb continuity

- Added revision-keyed uniform-grid indexes for road nodes and baked segment samples. Node snapping, nearest-road snapping, and angle-snap ray tests now inspect local candidates rather than scanning the complete graph.
- Kept exact nearest-node and nearest-polyline distance checks after candidate filtering; the spatial index is an acceleration structure, not an approximation.
- Updated road-editor preview snapping to use the bridge's indexed node-pick query rather than iterating the packed node buffer on each refresh.
- Added an explicit junction curb-inner boundary derived from each approach's road cross-section. Junction curb returns now use the same curb-foot location as straight approaches, including shoulder offsets, addressing the inferred-width mismatch that could leave a seam.
- Reversed the shared rounded curb profile so the lower bevel rolls roadward before reaching the sidewalk, for both straight and junction curbs.
- Added regression tests for local node/segment picking, index rebuild after node movement, exact nearest-segment behavior, and curb-profile orientation.
- Road mesh generation and tangent-basis generation now run on a dedicated Rust worker from an immutable Roads/Terrain snapshot. The previous valid mesh remains visible while work is pending; results are tagged with a monotonic world-aware render revision and stale results are discarded. Godot mesh resource creation and upload remain on the main thread.
- Snapshot-copy time is separately profiled so the remaining main-thread handoff cost can be measured.
- Road geometry is partitioned into 256 m world-space ownership chunks. Chunk signatures include segment/profile inputs, endpoint junction topology, and terrain revision. The worker now regenerates geometry and tangents only for chunks whose signatures differ from the last main-thread-acknowledged state; worker-side spatial indexes select only the segments and junction nodes owned by each changed chunk, and removed chunks are reported separately.
- Godot retains unchanged chunk MeshInstances, converts at most two chunk payloads into packed arrays per frame, and uploads at most two changed/removed chunks per frame. Chunk signatures are acknowledged only after the corresponding mesh update is applied, so stale worker results and interrupted upload queues cannot advance the worker's baseline incorrectly.
- The worker still clones the complete Roads/Terrain snapshot and scans graph inputs to compute chunk signatures. Terrain currently contributes a global revision, so terrain edits invalidate all road chunks. Cheaper immutable snapshots, per-terrain-chunk invalidation, long-segment splitting, and independent road LODs remain follow-up work in this integrated PR.

## 2026-12-28 — PR 121: Separate road geometry invalidation from node edits

**What changed**
- Split the road graph revision from the rendered-geometry revision. Adding an isolated road point still invalidates editor snapping/preview data, but no longer forces the renderer to regenerate every road mesh.
- Cache the packed road-node buffer in the road editor and refresh it only when the graph revision changes, avoiding repeated full-buffer transfers and scans during one input/preview update.
- Switch the road renderer to the geometry revision so only changes that affect visible road geometry trigger a full mesh rebuild.

**Performance scope and validation limits**
- This removes unnecessary whole-network rebuilds for node-only placement. Committing a segment still rebuilds the current monolithic road mesh; incremental segment/junction mesh rebuilding remains necessary if segment commits continue to hitch on large networks.
- Existing performance scopes around road mesh rebuilding and bridge geometry fetch can measure that remaining cost. Cargo tests/build, GDExtension build, and Godot runtime profiling have not been run here.


## 2026-12-28 — PR 120: Shared rounded curb profile and stronger shallow-angle trim

**What changed**
- Use one rounded curb cross-section for straight approaches and junction returns. The profile moves outward through a smooth arc before rising to sidewalk height, replacing the straight-road ramp and the junction's mismatched two-face bevel.
- Increase shallow-angle sidewalk run-out from a half-width to a full-width tangent-based request, with a 55% per-end segment cap to preserve a minimum approach length.
- Add a focused regression for the shallow-angle run-out calculation and cap.

**Validation**
- Source and project tracking updated. Cargo tests/build, GDExtension build, and Godot 4.7.2 runtime/visual validation have not been run here.


## 2026-12-28 — PR 119: Shaped junction curbs and skew-X groundwork

**What changed**
- Replace the junction's flat vertical curb slab with a configured-width lower curb face and an upper bevel that transitions into the sidewalk surface.
- Carry curb width alongside curb height in the shared junction-corner data so the renderer uses the road profile's dimensions.
- Add a geometry test for finite sidewalk returns around a four-arm skew-X layout.

**Known scope limits**
- Crosswalk ramp placement still needs explicit crossing metadata; no generic corner-wide slope is applied because that would distort ordinary sidewalk returns.
- Elongated skew-X footprint/pullback behavior is covered as a named geometry case, but full footprint tuning and visual validation remain pending.
- Road-line clipping beyond extreme sidewalk trims remains a known follow-up.

**Validation**
- Source changes committed for review. Cargo tests/build, GDExtension build, and Godot 4.7.2 visual validation remain pending.

## 2026-12-28 — PR 118: Align junction sidewalk debug and cross-section materials (in review)

**What changed**
- Draw one sidewalk debug centerline halfway between the generated inner and outer sidewalk return curves instead of outlining both boundaries.
- Render the widened transition between the carriageway junction patch and the independently trimmed curb edge as asphalt, not a broad concrete slab. Keep the curb face concrete and the sidewalk surface separate.
- This is a material/cross-section alignment correction; curb slope/profile geometry and robust crowded-return collision handling remain follow-ups.

**Validation**
- Source changes committed for review. Cargo tests/build, GDExtension build, and Godot 4.7.2 visual validation remain pending.

## 2026-12-28 — PR 117: Correct junction winding and adaptive sidewalk returns (in review)

**What changed**
- Correct junction asphalt/concrete and flat quad triangle winding for Godot's clockwise front-face convention while keeping top-surface lighting normals upward.
- Give each sidewalk approach side an independent trim, separate from carriageway trim and the opposite sidewalk.
- Use bounded cubic sidewalk returns so long shallow-angle connections become nearly straight instead of being pulled into extreme curves.
- Increase trim on shallow adjacent arms, capped to a fraction of the approach length; align sidewalk debug paths with the side-specific trim.
- Keep the existing shared solver and arbitrary arm-count model; multi-arm stress validation remains required.

**Validation**
- Source changes committed for review. Cargo tests/build, GDExtension build, and Godot 4.7.2 visual validation remain pending.

## 2026-12-28 — PR 116: Restore junction rendering and intersection-aware debug paths (merged)

**What changed**
- Generate junction surfaces and curb/sidewalk returns before deciding whether approach meshes should be trimmed; only trim a layer when its replacement junction geometry was successfully produced.
- Normalize junction triangle and flat corner-quad winding to upward-facing normals so patches and sidewalks remain visible with back-face culling.
- Preserve the strict convex-hull algorithm and reinsert collinear boundary seam samples in edge order, without duplicating shared hull corners.
- Clip debug lane and sidewalk vectors at their junction mouths, draw solved lane-to-lane connectors and curved sidewalk returns, and keep one-way arrows outside junction footprints.

**Validation**
- Implementation committed for review. Cargo tests/build, GDExtension build, and Godot 4.7.2 runtime/visual validation remain pending.

## 2026-12-28 — PR 115: Preserve junction mouth boundary vertices (merged)

**What changed**
- Retain collinear vertices that lie along the convex junction perimeter instead of removing them as redundant hull points.
- Preserve approach-mouth seam vertices so the junction surface can meet trimmed carriageway edges at their exact sampled positions.
- Add a focused convex-hull regression test for collinear perimeter points while ensuring interior points remain excluded.

**Validation**
- The user's workspace test output identified a mouth-boundary continuity failure after PR #114. PR #115 retained collinear seam points; subsequent runtime inspection exposed renderer and debug-path integration gaps addressed by PR #116.

## 2026-12-28 — PR 114: Shared junction solver foundation (merged)

**What changed**
- Replace the old endpoint hull/trim queries with a shared mouth-based solver used by junction outlines, road trimming, graded surface triangles, curb returns, and lane-connector data.
- Support two-arm bends as local junction patches while leaving nearly straight two-arm joins unpatched.
- Preserve material ownership by approach sector and reject incompatible shared endpoint heights or curb profiles instead of silently averaging/maxing them.
- Trim sidewalk end caps with the road mouth and render sampled curved sidewalk/curb returns.
- Add lane-to-lane connector paths as simulation data; traffic routing does not consume these paths yet.

**Validation**
- Source changes are committed to the feature branch. Cargo tests/build and Godot 4.7.2 runtime/visual validation have not been run in this environment. Geometry stress coverage remains incomplete; see PR description.

## 2026-12-28 — PR 113: Extend approach grades into junction surface (in progress)

**What changed**
- Carry each approach's outward vertical grade into the junction boundary elevations instead of assigning every boundary vertex the shared endpoint height.
- Preserve the 0.05 m shared-node elevation consistency guard; all approaches must still meet at a compatible common node height.
- Select the grade from the approach whose carriageway edge is nearest each junction hull vertex.

**Validation**
- The user's latest test output shows the shared-endpoint fixture correction now reaches the non-flat assertion, but the generated mesh remains flat. This implementation addresses that missing grade propagation. Cargo tests/build and Godot validation have not yet been run.

## 2026-12-28 — PR 112: Correct graded junction test fixture (in progress)

**What changed**
- Correct the four-material graded-junction test so every approach has the same fixed elevation at the shared center node.
- Preserve distinct far-end elevations so the test still verifies a non-flat junction surface and deterministic material ownership.
- This corrects a test fixture that contradicted the shared-node elevation rule added in PR #110; it does not relax that runtime validation.

**Validation**
- The failure was reported by the user's `cargo test --workspace` output. The corrected test has not yet been run; Cargo workspace validation is pending.

## 2026-12-28 — PR 111: Road segment termination at junctions (merged)

**What changed**
- Added per-endpoint centerline exit-distance queries against the junction footprint.
- Trimmed carriageway, shoulders, curbs, sidewalks, sidewalk caps, and markings to the junction boundary; ordinary two-arm bends remain untrimmed.
- Retained the convex-hull footprint; curved sidewalk returns and broader short-link handling remain follow-up work.

**Validation**
- Tests were authored but not run before merge. Godot visual validation remains pending.

## 2026-12-28 — PR 110: Junction generation correctness corrections (merged)

**What changed**
- Restricted full junction outlines and triangle patches to graph nodes with at least three connected approaches. Two-arm nodes remain ordinary road bends rather than receiving an intersection fill.
- Added a shared-node elevation consistency check. A junction now declines generation when connected road endpoints disagree by more than 5 cm, rather than averaging incompatible endpoint heights into a visually misleading patch.
- Added regression tests for two-arm bend exclusion and inconsistent fixed endpoint elevations.

**Validation**
- Tests are authored but have not yet been run. Godot visual validation is still required. This change does not yet replace the convex-hull footprint or trim road strips at the junction boundary.



A chronological log of merged pull requests, with pending PR work listed separately at the end. Dates use the project's local date (America/Chicago).

## 2026-12-22 — [PR #1: Fix continuous road segment dragging](https://github.com/waffle58/city_sim/pull/1)

**What changed**
- Allowed repeated drag updates after a straight road segment becomes a curved segment.
- Passed the normalized grab parameter through the editor and bridge so the grabbed point stays consistent as the curve changes length.
- Added a small drag threshold so a selection click or minor cursor movement does not immediately bend the road.
- Added a regression assertion for repeated drag updates.

**Why**
The original drag path converted a straight segment into a cubic curve on the first update, then rejected later updates because the segment was no longer straight. The normalized parameter also avoids treating a distance along the curve as if it were a stable curve parameter.

## 2026-12-22 — [PR #2: Use quadratic curves for simple road dragging](https://github.com/waffle58/city_sim/pull/2)

**What changed**
- Changed simple click-and-drag road editing to calculate a single quadratic Bézier control point from the fixed endpoints, cursor position, and normalized grab parameter.
- Clamped the grab parameter away from the endpoints to keep the control-point calculation numerically stable.
- Updated the regression test to check for quadratic output and repeated drag updates.

**Why**
Quadratic Bézier geometry gives the simple drag workflow one control point and a more direct, predictable curve shape. Complex select-then-edit controls and circular arcs remain separate planned work, not part of this patch.

## 2026-12-22 — [PR #3: Fix persistent road ID handling](https://github.com/waffle58/city_sim/pull/3)

**What changed**
- Replaced pathfinding and route code that treated persistent node or segment IDs as dense vector indices with ID-based lookups.
- Ensured ID allocation counters advance beyond the highest IDs present when road maps are rebuilt.
- Added validation for duplicate IDs and segments whose endpoint nodes do not exist.
- Added regression coverage for compaction, stale counters, malformed IDs, and pathfinding with sparse IDs.

**Why**
Road IDs must remain stable when roads are deleted, storage vectors compact, maps are rebuilt, and saves are loaded. Treating an ID as a vector position can select the wrong object or access an invalid index once IDs are sparse.

## 2026-12-22 — [PR #4: Improve city-builder camera controls](https://github.com/waffle58/city_sim/pull/4)

**What changed**
- Reworked the standard camera into an orbit-style city camera with a 60-degree vertical field of view, adjustable from 45 to 70 degrees.
- Added ground-plane WASD movement, Shift speed boost, and Q/E yaw rotation.
- Added right-mouse drag orbit/tilt, middle-mouse drag panning, and scroll-wheel zoom with distance limits.
- Reserved Shift+right-click for road-editor actions so those actions do not conflict with camera orbit.
- Documented a future six-axis free/drone camera in `PLANNED_FEATURES.md`.

**Why**
The previous camera controls lacked the orbit, tilt, and conventional middle-mouse pan needed for flexible city inspection. The goal is a city-builder-style perspective that remains adjustable rather than locking the player into an isometric view.

## 2026-12-22 — [PR #5: Fix city camera height and vertical controls](https://github.com/waffle58/city_sim/pull/5)

**What changed**
- Corrected the orbit transform so the camera sits behind its focus point instead of being positioned below the map.
- Reworked startup initialization to derive the orbit direction, pitch, distance, and ground-plane focus from the camera's actual forward vector.
- Adjusted the pitch range so right-drag can move from the elevated city view toward a near-level view.
- Added R/F controls to raise and lower the camera's orbit focus, with Shift for faster vertical movement.
- Updated the planned camera controls in `PLANNED_FEATURES.md`.

**Why**
The previous orbit transform used the wrong direction for the camera's backward axis, which placed the camera below its focus point. Startup calculations also produced an invalid orbit setup, while the lack of vertical movement made it difficult to recover camera height or inspect the map from different elevations.


## 2026-12-23 — [PR #8: Add cargo verify build-and-test shortcut](https://github.com/waffle58/city_sim/pull/8)

**What changed**
- Added an initial Cargo alias intended to run the workspace build and test suite.
- The shell-style `&&` command was not valid Cargo alias syntax and was subsequently superseded by the xtask approach in PR #9.

**Why**
A single command was requested to run the project's build and tests. The initial alias did not invoke a shell, so the command composition did not work as intended.

## 2026-12-23 — [PR #10: Audit and fix persistent road node ID handling](https://github.com/waffle58/city_sim/pull/10)

**What changed**
- Updated citizen spawning at road nodes to resolve persistent node IDs through the road lookup.
- Corrected bridge-side conversion from dense vector positions to persistent node IDs.
- Added regression tests for valid sparse IDs and unknown IDs.

**Why**
Road node IDs are stable identifiers and must not be treated as vector positions after deletion or compaction.

## 2026-12-23 — [PR #11: Fix road ID compaction regression test setup](https://github.com/waffle58/city_sim/pull/11)

**What changed**
- Added a first attempt to repair the persistent-road-ID compaction regression test.

**Follow-up**
- This change was later reverted after the test setup remained invalid. PR #14 replaces the flawed setup with a graph that preserves a connected node during compaction.

## 2026-12-23 — [PR #13: Fix road ID compaction regression test setup](https://github.com/waffle58/city_sim/pull/13)

**What changed**
- Retried the test correction by deleting the default connecting segment before deleting node 0.

**Follow-up**
- Segment deletion also ran orphan cleanup and removed both endpoint nodes, so the subsequent node deletion failed. PR #14 replaces this setup with a second connection that keeps the surviving node alive.

## 2026-12-23 — [PR #14: Fix road ID compaction regression test setup](https://github.com/waffle58/city_sim/pull/14)

**What changed**
- Reworked the regression-test graph so node 1 remains connected while node 0 is deleted through the normal cascading node-deletion path.
- Verified the intended sparse-ID/compaction scenario: the newly allocated node receives persistent ID 3 while occupying vector slot 2.
- Reconciled the planned road-system milestone sequence.

**Why**
The earlier test setups deleted the only segment connecting the default nodes, and orphan cleanup removed both endpoints. The corrected setup keeps one node alive through a second connection so the test actually exercises vector compaction.

## 2026-12-23 — [PR #15: Restore right-click editor actions without losing camera orbit](https://github.com/waffle58/city_sim/pull/15)

**What changed**
- Restored plain right-click cancellation of an in-progress road chain and plain right-click deselection in Select mode.
- Deferred camera orbit until a right-button drag crosses a 6-pixel movement threshold.
- Preserved Shift+right-click editor actions and middle-button camera panning.
- Moved continuous auto-intersection during drag, including ghosted preview geometry, into the planned sequence after geometry consolidation and intersection reliability.

**Why**
Camera orbit had consumed stationary right-clicks, preventing editor cancellation and deselection. Distinguishing a click from a drag restores both actions without removing right-drag orbit.

## 2026-12-23 — [PR #16: Document road editing research and interaction design](https://github.com/waffle58/city_sim/pull/16)

**What changed**
- Added `ROAD_EDITING_DESIGN.md` documenting the player-facing road construction patterns in Cities: Skylines, network selection/manipulation patterns in Move It!, and the current City Sim road editor.
- Defined the intended separation between simple click-and-drag editing and complex select-then-manipulate-handle editing.
- Updated the planned road-system sequence to make geometry consolidation, intersection reliability, road profiles, mesh/material work, and advanced editing explicit milestones.

**Why**
The road editor needs a deliberate interaction contract before more tools and curve types are layered onto it. The research distinguishes documented user-facing behavior from assumptions about proprietary implementations.

## 2026-12-23 — [PR #17: Consolidate road curve geometry operations](https://github.com/waffle58/city_sim/pull/17)

**What changed**
- Consolidated straight, quadratic Bézier, and cubic Bézier evaluation, analytic derivatives, tangent generation, and curve baking into shared geometry helpers.
- Reused de Casteljau subdivision for manual segment splits and automatic intersection splits.
- Added a shared closest-point projection for road picking and distance-along queries.
- Added regression tests for curve endpoints/derivatives, subdivision fidelity, and polyline projection.

**Why**
Intersection work and future curve families need consistent geometry operations. Sharing evaluation, splitting, and projection also removes duplicated paths that could otherwise disagree during editing and topology changes.

## 2026-12-23 — [PR #18: Align intersection roadmap and catch up project updates](https://github.com/waffle58/city_sim/pull/18)

**What changed**
- Combined intersection reliability and continuous automatic-intersection ghost previews into one road-system milestone.
- Reconciled the planned road-system sequence and clarified the dependency order for road profiles and rendering work.
- Updated this changelog with the preceding road-editing research and geometry-consolidation work.

**Why**
Intersection topology and its live preview need to be designed and validated as one workflow. Keeping them in a single milestone makes preview/commit consistency an explicit requirement.

## 2026-12-23 — [PR #19: Build reliable road intersections with live previews](https://github.com/waffle58/city_sim/pull/19)

**What changed**
- Improved intersection calculations with higher-precision parameters, per-segment deduplication, endpoint-node reuse, and rejection of collinear overlaps.
- Made automatic-intersection commits atomic by staging graph changes before replacing the live graph.
- Added a non-mutating intersection preview that shares the road geometry/crossing calculation used by commit.
- Added ghost intersection markers while drawing straight, quadratic, and cubic roads.
- Added regression coverage for shared junction nodes, shallow-angle crossings, overlap rejection, endpoint-adjacent intersections, preview non-mutation, and atomic failure.

**Why**
Road drawing needs predictable topology and a preview that accurately represents the graph changes that will be committed. Failed or ambiguous operations must not leave partially modified road networks.

## 2026-12-23 — [PR #20: Add editable save-owned road profiles](https://github.com/waffle58/city_sim/pull/20)

**What changed**
- Replaced index-based road types with save-owned profiles using stable persistent IDs.
- Added profile properties for display name/category, width, lane count, travel direction, speed limit, surface key, sidewalk width, and shoulder width.
- Added profile creation, duplication, editing, deletion guards, and assignment to road segments.
- Made profile edits affect all segments using that profile; preserved profile assignments through road splitting and automatic intersections.
- Applied one-way direction and speed limits to pathfinding behavior, with route-cache invalidation when profile data changes.
- Bumped the save format to version 18, retaining version 17 compatibility and normalizing legacy road-type data.
- Corrected the endpoint-adjacent intersection test to expect degree 3 at the reused endpoint.
- Updated the roadmap and planned profile portability/extensibility work.

**Why**
Roads need editable, persistent structural definitions rather than fixed presets or fragile array indices. Save-owned profiles make road configuration reusable and allow future rendering and editing systems to build on stable data.

## 2026-12-23 — [PR #21: Fit prototype editor UI to a 1080p viewport](https://github.com/waffle58/city_sim/pull/21)

**What changed**
- Set the default Godot viewport and window size to 1920×1080.
- Anchored the editor context panel within the available viewport and added vertical scrolling so its controls remain reachable.
- Kept the existing prototype layout and disabled horizontal scrolling.
- Clarified in the planned features that this is an interim usability fix, not the final UI redesign.

**Why**
The growing road/profile controls exceeded the available screen space. This makes the prototype usable at the chosen 1080p baseline without prematurely investing in the planned full editor redesign.

## Release numbering transition

The entries above use the repository-wide GitHub PR numbers from the initial development phase. Starting with the first versioned game update, ordinary project discussion uses the release-PR number followed by the permanent GitHub PR number in parentheses: **PR 1 (22)**, **PR 2 (23)**, and so on. The formal identifier records the version, release-PR number, GitHub PR number, and development stage; for example, **`0.01-1-22-PreAlpha`** and **`0.01-2-23-PreAlpha`**. The release-PR counter resets to #1 for each new version/update, while GitHub's repository-wide PR numbering continues. See [PLANNED_FEATURES.md](PLANNED_FEATURES.md) for the versioning policy and release milestones.

## 2026-12-23 — [PR 1 (22): 0.01-1-22-PreAlpha — Road rendering and intersection foundations](https://github.com/waffle58/city_sim/pull/22)

**What changed**
- Redefined road profile width as a total cross-section budget, with lane, sidewalk, shoulder, and reserved median allocations.
- Added side-specific sidewalk and shoulder overrides, carriageway/lane-width calculations, and minimum lane-width validation.
- Migrated the save format to version 19 and added compatibility handling for earlier road-width semantics.
- Updated lane placement and sidewalk offsets to use the cross-section allocation.
- Added separate batched asphalt, concrete, and lane-marking geometry, plus initial junction outline generation from connected carriageway boundaries.
- Replaced the single-color road renderer with separate material batches.

**Why**
This establishes the first versioned road-rendering foundation: road profiles now describe the complete cross-section, and rendering can represent carriageways, pedestrian space, markings, and basic junction surfaces independently.

**Follow-up**
The workspace test run reported two failures in legacy road-profile normalization and a junction-outline vertex-count assumption. Their corrections are being handled in PR 2 (23), formal identifier 0.01-2-23-PreAlpha; do not treat those fixes as included in PR 1 (22).


## 2026-12-23 — [PR 3 (24): 0.01-3-24-PreAlpha — Shared road texture material foundation](https://github.com/waffle58/city_sim/pull/24)

**What changed**
- Added reusable asphalt and concrete ShaderMaterials with optional albedo, tangent-space normal, and packed ORM inputs.
- Added the shared road-surface shader, procedural fallback grain, organized Godot material folders, and future marking-mask slots.
- Documented the texture budget, shared-resource strategy, and future chunked-rendering/LOD direction.

**Follow-up**
- The initial shader projected the main road surfaces along world X/Z. PR 4 (25), formal identifier `0.01-4-25-PreAlpha`, corrects this to road-aligned ribbon UVs and supplies real placeholder map assets. Junction patches remain temporarily world-aligned pending proper junction mapping.


## 2026-12-23 — [PR 4 (25): 0.01-4-25-PreAlpha — Road-aligned texture mapping and placeholder assets](https://github.com/waffle58/city_sim/pull/25)

**What changed**
- Changed road ribbon UVs to use centerline distance and lateral distance, so asphalt and concrete textures follow road direction and retain physical scale across widths.
- Added tangent-space normal sampling oriented from road-surface position/UV derivatives.
- Added placeholder albedo, normal, and ORM SVG maps for asphalt and concrete, plus shared detail variation and sample marking masks.
- Kept junction patches temporarily world-aligned and documented that segment splits still restart longitudinal texture phase.

**Follow-up**
- Godot 4.7 reported a shader parser error in the normal sampler declaration, preventing the road material from loading. PR 5 (26), formal identifier `0.01-5-26-PreAlpha`, removes the unsupported default-normal hint and cleans the GDScript warnings reported during startup.

## 2026-12-23 — [PR 5 (26): `0.01-5-26-PreAlpha` — Fix Godot road shader and startup warnings](https://github.com/waffle58/city_sim/pull/26)

**Status:** Merged; the user confirmed the startup/shader fix works.

**Proposed changes**
- Remove the unsupported `hint_default_normal` sampler hint while retaining Godot's documented `hint_normal` import hint and texture filtering/repeat settings.
- Rename camera/editor locals that shadow built-in identifiers or are declared in confusable scopes.
- Preserve road geometry, road-aligned UVs, material parameters, and editor behavior.

**Validation**
- Not run in Godot 4.7 in this environment. Verify shader compilation, material loading, road visibility, and a clean GDScript reload in the editor.


## 2026-12-23 — [PR 6 (27): `0.01-6-27-PreAlpha` — Improve road materials and scene lighting](https://github.com/waffle58/city_sim/pull/27)

**Proposed changes**
- Replace high-contrast placeholder speckle patterns with broader, lower-contrast asphalt and concrete albedo variation.
- Raise asphalt and concrete base values for developer readability and tune roughness, normal strength, and procedural detail.
- Inspect the existing scene lighting before adding anything: the main scene had a directional light but no WorldEnvironment/sky resource. Add a procedural sky for ambient fill and a slightly stronger angled directional light with shadows.
- Lighten the WIP terrain base color modestly without introducing a new terrain texture system.

**Validation**
- Not run in Godot 4.7 in this environment. Check scene/resource parsing, sky and shadow appearance, material import, and road/terrain balance in the editor.


## 2026-12-23 — [PR 7 (28): `0.01-7-28-PreAlpha` — Stabilize terrain and scene lighting](https://github.com/waffle58/city_sim/pull/28)

**Diagnosis**
- The Rust terrain mesh exports upward-facing vertex normals and upward-facing triangle winding; the reported top-dark/underside-white split is not explained by an inverted terrain mesh normal.
- PR 6 (27) introduced sky-based ambient lighting while retaining the previous directional-light transform. This follow-up removes hemisphere-dependent ambient contribution from the terrain's basic illumination path and makes the key-light direction explicit.

**Proposed changes**
- Use a neutral, color-based ambient fill so terrain illumination does not depend on the procedural sky's upper/lower hemisphere radiance.
- Replace the opaque directional-light transform with an explicit downward-facing rotation and slightly moderate its energy.
- Keep the procedural sky as the visible background, retain two-sided terrain rendering for now, and leave terrain geometry/material color otherwise unchanged.

**Validation**
- Not run in Godot 4.7 in this environment. Verify that the terrain top is evenly readable, the underside is no longer blown out, and road/terrain contrast remains usable. Check both close and overview views.

## 2026-12-23 — [PR 8 (29): `0.01-8-29-PreAlpha` — Terrain rendering diagnostics and generated import cleanup]

**Reported behavior**
- Terrain renders nearly black from above and very pale from below; the issue persisted after the previous ambient-light adjustment.
- Roadbed appearance remains unresolved and is being tracked separately from terrain illumination.

**Changes under test**
- Restore back-face culling on the terrain material instead of rendering both sides with the same material.
- Temporarily disable SSAO and directional shadows to isolate whether either is producing the severe contrast.
- Increase neutral ambient fill while keeping the visible procedural sky.
- Ignore generated Godot `.import` metadata so regenerated sidecars do not repeatedly appear as untracked changes.

**Validation**
- Not run in Godot 4.7 in this environment. This is a diagnostic rendering change; verify the terrain from above and below, then re-enable shadows/SSAO individually after the surface orientation and lighting are understood.
- Existing tracked `.import` files are not automatically removed by the ignore rule.


## In progress — [PR 9 (30): `0.01-9-30-PreAlpha` — Terrain and road rendering optimization](https://github.com/waffle58/city_sim/pull/30)

**Scope**
- Add per-chunk terrain revision access and rebuild only modified terrain chunks.
- Generate two terrain index LODs and pass them to Godot's procedural ArrayMesh LOD interface.
- Add terrain mesh winding/normal regression coverage while retaining two-sided rendering until Godot visual validation confirms the front-face convention.
- Remove high-frequency procedural and placeholder microdetail from road materials to reduce distance aliasing; disable placeholder normal-map detail pending proper source textures.
- Add lightweight dirty-chunk rebuild timing output.

**Validation**
- Rust and Godot builds/tests have not yet been run in this environment. Validate ArrayMesh LOD transitions and chunk seams in Godot 4.7, inspect road materials at close and overview distances, and profile before/after.
- Per-chunk LOD may expose boundary discontinuities when adjacent chunks select different levels; inspect seams carefully before treating LOD as production-ready.


## In progress — [PR 10 (31): `0.01-10-31-PreAlpha` — Fix terrain LOD build errors](https://github.com/waffle58/city_sim/pull/31)

**Reported build issue**
- Move the terrain LOD row endpoint calculation into the outer row-loop scope so it remains available when advancing to the next row. The previous placement declared `next_j` inside the inner column loop, then referenced it after that scope ended.
- Remove an unused local binding in the junction outline existence check without changing its early-return behavior.

**Validation**
- Awaiting a fresh workspace build and test run. No runtime or Godot validation is claimed.


## 2026-12-23 — [PR 11 (32): `0.01-11-32-PreAlpha` — Diagnose black terrain with unshaded material](https://github.com/waffle58/city_sim/pull/32)

**What changed**
- Added a temporary unshaded terrain material setting to distinguish lighting/normal problems from mesh/material/bridge problems.

**Follow-up**
- The user tested the merged change, but terrain remained black on top and white underneath. Godot logged a `SpatialMaterial remapped parameter not found` warning containing the diagnostic comment text. The warning indicates the comment was parsed as a material parameter, so the diagnostic setting was not reliably tested. PR 12 (33) removes that invalid comment and retains the unshaded setting for a clean retest.

**Validation**
- User reported no visible change. The intended unshaded diagnostic result is inconclusive until the corrected scene is tested in Godot 4.7.


## In progress — [PR 12 (33): `0.01-12-33-PreAlpha` — Correct terrain diagnostic scene serialization](https://github.com/waffle58/city_sim/pull/33)

**Scope**
- Remove the `#` diagnostic comment from the serialized Godot scene resource. Godot interpreted the comment text as a legacy material parameter, preventing a trustworthy unshaded-mode test.
- Keep `shading_mode = 1` and all other terrain, road, mesh, and lighting settings unchanged so the user can retest the intended diagnostic.

**Validation**
- Static scene-file correction only. Godot 4.7 runtime validation has not been performed; retest in the editor and confirm the warning is gone.


## In progress — [PR 13 (34): `0.01-13-34-PreAlpha` — Rebuild terrain material handoff](https://github.com/waffle58/city_sim/pull/34)

**Scope**
- Make the terrain material handoff explicit at the generated ArrayMesh surface and MeshInstance3D levels instead of relying only on the instance-wide material override.
- Add a visible unshaded magenta fallback when the exported terrain material is missing, plus startup logging of the selected material resource/class.
- Preserve Rust-owned terrain geometry, chunk revisions, LOD index buffers, normals, and scene lighting so the test isolates material assignment rather than changing several systems at once.

**Validation**
- Static code/scene review only; Godot 4.7 runtime validation has not been performed. After merging, check whether the terrain becomes the configured unshaded green. If the fallback warning appears, the scene export is not reaching the renderer. If the material is logged but terrain remains black/white, the next investigation should move below material assignment into mesh surface data/rendering.


## 2026-12-23 — [PR 14 (35): `0.01-14-35-PreAlpha` — Correct terrain unshaded diagnostic enum](https://github.com/waffle58/city_sim/pull/35)

**Root cause**
- The previous terrain diagnostic set `shading_mode = 1`, which Godot 4 maps to `SHADING_MODE_PER_PIXEL`, not `SHADING_MODE_UNSHADED`.
- Godot 4 defines `SHADING_MODE_UNSHADED = 0`, `SHADING_MODE_PER_PIXEL = 1`, and `SHADING_MODE_PER_VERTEX = 2`. The earlier "unshaded" tests were therefore still lit and could not isolate lighting/normals as intended.

**What changed**
- Set the scene terrain material to actual unshaded mode (0), making the diagnostic independent of lighting and normals.
- Retained the explicit generated-mesh material handoff from PR 13 (34).

**User validation**
- The user confirmed that the terrain now renders as a uniform bright green on both sides. This verifies that the generated terrain is visible and the configured material reaches it. The result does not validate lit shading, normals, or the final terrain appearance.


## 2026-12-23 — [PR 16 (37): `0.01-16-37-PreAlpha` — Correct terrain face-culling orientation](https://github.com/waffle58/city_sim/pull/37)

**What changed**
- Restored per-pixel terrain shading and changed the terrain material to `cull_mode = 1` after the user observed that `cull_mode = 0` hid the top surface and exposed the underside.
- Kept Rust mesh winding, vertex normals, LOD data, and scene lighting unchanged.

**User validation**
- The user confirmed that culling now exposes the terrain from the correct side, but the top remains black. This narrows the remaining issue to lighting/normal response, not visibility or material assignment.

**Follow-up**
- PR 17 (38) corrects the ambient-light source enum.


## In progress — [PR 17 (38): `0.01-17-38-PreAlpha` — Enable configured color ambient lighting]

**Scope**
- Change Godot Environment `ambient_light_source` from 1 (disabled) to 2 (color).
- Keep the existing neutral ambient color and energy, directional light, terrain material, mesh data, normals, and culling unchanged.
- This activates the ambient color/energy already configured in the scene; it does not alter terrain geometry or introduce textures.

**Validation**
- Static scene review only; Godot 4.7 runtime validation has not been performed. Verify that the terrain top is no longer black. If it remains black or reacts incorrectly, use a temporary world-space normal visualization and inspect the actual generated Godot mesh before changing Rust normals or light direction.


## In progress — [PR 18 (39): `0.01-18-39-PreAlpha` — Improve road surface texture mapping and material controls]

**Scope**
- Replace the scalar UV multiplier with per-material world-space tile dimensions in metres, allowing different source texture footprints (including non-square maps).
- Set conservative initial repeats of 4.0 m for asphalt and 3.4 m for concrete, with independent material parameters.
- Remove broad procedural UV variation responsible for the wavy appearance; retain only low-amplitude fallback grain.
- Enable normal-map sampling conservatively and keep the existing shared albedo/normal/ORM material interface.
- Preserve the 2K-ready import path: mipmaps are enabled and the current import settings request GPU-compressed textures. SVG files remain placeholders for replacement with 2048×2048 seamless PBR maps.

**Known follow-up**
- Longitudinal UV phase still restarts at segment starts, and junctions still use provisional world-aligned UVs. This PR does not claim those seams are solved; a stable network-distance phase and consistent junction mapping need a separate, tested bridge change.

**Validation**
- Static shader/material and project-plan review only. Godot 4.7 shader compilation and in-game close/overview visual testing have not been run here. Verify material scale, normal strength, junction transitions, and tiling visibility after inserting real textures.
## In progress — [PR 19 (40): `0.01-19-40-PreAlpha` — Plan geometry-defined road marking overlays](https://github.com/waffle58/city_sim/pull/40)

**Scope**
- Prioritize a geometry-defined road-marking overlay system ahead of the next proper-intersection implementation.
- Define marking shape and placement through generated geometry or geometry-defined UV regions; keep the separate overlay texture/material responsible only for paint appearance, never its shape.
- Support variable marking dimensions and layouts independently of the texture asset, including lane lines, dashes, tapers, stop bars, arrows, and crosswalk patterns.
- Keep the overlay independent from base asphalt textures and road structural geometry, and make it consume lane/profile and road-curve data.

**Validation**
- Planning/documentation change only. No renderer implementation or runtime validation is included.

## In progress — [PR 20 (41): `0.01-20-41-PreAlpha` — Use road PBR textures as authoritative material data]

**What changed**
- Point asphalt and concrete material resources at their existing PNG albedo, normal, and ORM maps instead of the obsolete SVG placeholders.
- Stop multiplying source albedo by a scalar tint, so the texture's authored color is displayed directly (apart from the intentionally subtle procedural/detail variation).
- Use the packed ORM channels directly for ambient occlusion (R), roughness (G), and metallic (B), rather than allowing scalar overrides to suppress or weaken the map data.
- Retain per-material world-space texture sizing and conservative normal-map strength.

**Validation**
- Static resource/shader review only. Godot 4.7 shader compilation, texture import verification, and in-game visual testing have not been run here. After pulling, allow Godot to import the PNGs and verify that the maps appear correctly on asphalt and concrete.

## In progress — [PR 21 (42): `0.01-21-42-PreAlpha` — Establish a lean road shader and runtime performance reporting]

**What changed**
- Disable tangent-space normal mapping entirely in the shared road shader for a clean, low-cost baseline; remove its texture binding, derivative tangent-frame work, procedural grain, and unused detail sampling.
- Keep albedo and packed ORM maps active so source color, AO, roughness, and metallic data remain represented.
- Increase the physical road texture footprint to reduce repeated high-frequency detail; asphalt uses a larger cross-road footprint to avoid the visibly doubled tile across typical road widths.
- Add a lightweight Godot runtime performance reporter. After a short warm-up it prints rolling five-second frame-time distributions (average, p50, p95, p99, min, max), derived FPS, engine process/physics timings, rendering object/primitive/draw-call counts, video/texture/static memory, and scene object counts.
- Keep concrete albedo untinted; the current evidence does not isolate whether its brown cast originates in the source albedo or scene lighting, so no speculative global lighting adjustment is included.

**Validation**
- Static GDScript, scene, material, and shader review only. Godot 4.7 execution and shader compilation have not been run here. Use a normal rendered run (not headless) and compare the printed reports in the same scene/camera position before and after the change.

## In progress — [PR 22 (43): `0.01-22-43-PreAlpha` — Correct Godot 4.7 profiler monitor names and units]

**What changed**
- Use Godot 4.x frame-suffixed rendering monitor constants for rendered objects, primitives, and draw calls.
- Convert engine process and physics timings from seconds to milliseconds before reporting, matching the profiler's frame-time units.

**Validation**
- Checked monitor names and units against the Godot 4.x Performance class documentation. Runtime validation on Godot 4.7.2 remains pending.


## In progress — [PR 23 (44): 0.01-23-44-PreAlpha — Improve road texture continuity and runtime profiling]

**What changed**
- Use world-XZ texture projection for a shared coordinate space across road ribbons and junctions, eliminating per-segment UV phase resets.
- Increase asphalt texture footprint to 8 × 8 m and concrete to 6 × 6 m while retaining source albedo and ORM data.
- Remove redundant custom normal interpolation and fragment normal assignment; use geometric mesh normals. Normal mapping and procedural detail remain disabled.
- Clarify that process/physics timings are aggregate engine callback costs, not additional wall-clock frame latency.
- Add frame-budget counters for frames exceeding 16.67 ms and 33.33 ms.
- Add road rebuild timing for bridge buffer retrieval, mesh assembly, assignment, vertex count, and triangle count.
- Expand the scalability plan for texture memory, shared materials, GPU compression, mip/LOD tiers, atlases/arrays, and residency management.

**Validation**
- Static source review only. Godot 4.7.2 shader compilation, world-projection appearance, concrete color, and runtime profiling still require in-game validation. World-XZ projection prioritizes seamless isotropic surface mapping; inspect texture orientation on long straights and curves.


## In progress — [PR 24 (45): `0.01-24-45-PreAlpha` — Rank road anti-tiling and rendering performance methods]

**What changed**
- Compared anti-tiling approaches and ranked stochastic texturing first for asphalt, Wang tiles as the lower-runtime-cost fallback, and macro variation as a restrained complement.
- Deferred rotated multi-sampling and rejected texture bombing for continuous asphalt.
- Ranked performance work around profiling first, spatial road/terrain chunking, texture import/bandwidth policy, LOD/HLOD, material reuse/instancing, and conditional occlusion/texture-array/streaming work.
- Consolidated implementation into two planned PRs: road material anti-tiling/validation, followed by the city-scale rendering performance foundation.
- Added explicit visual, GPU/CPU, frame-time, rebuild, and memory validation gates.

**Validation**
- Planning and research documentation only. No renderer implementation, Godot shader compilation, or runtime performance change is included.


## 2026-12-23 — [PR 25 (46): 0.01-25-46-PreAlpha — Test stochastic anti-tiling on asphalt]

**What changed**
- Add an optional stochastic hex-tiling sampler to the shared road shader while retaining the existing world-XZ mapping as the baseline.
- Enable the experiment only on asphalt; keep concrete on the original single-sample path as a visual/performance control.
- Apply identical randomized coordinates and albedo-derived blend weights to albedo and ORM, preserving alignment between color and material response.
- Add a material-level switch and rotation/contrast controls for direct A/B testing.
- Update the road material guide, planned features, and UPDATES.md.

**Texture replacement assessment**
- The shader method itself works with existing texture files and requires no new noise map or offline preprocessing.
- Existing asphalt albedo/ORM maps still need to be seamless/tileable and stochastic in appearance. Replace them only if in-game inspection shows edge seams or directional patterns that do not tolerate randomized rotation. No texture assets are replaced in this PR.

**Validation**
- Static shader/material/documentation review only. Godot 4.7.2 shader compilation and in-game visual/performance testing have not been run here. The stochastic branch performs six material texture reads per fragment versus two in the baseline; compare GPU frame time in Godot Visual Profiler under identical conditions.


## 2026-12-23 — [PR 26 (47): `0.01-26-47-PreAlpha` — Skip unchanged road-segment drag updates](https://github.com/waffle58/city_sim/pull/47)

**What changed**
- Add a 0.001-world-unit cursor-delta guard to simple road-segment dragging, matching the existing node-drag guard.
- Skip the Rust bridge mutation and selected-segment highlight mesh rebuild when the cursor has not meaningfully moved.
- Preserve the existing drag threshold, grab parameter, and continuous update behavior while the cursor moves.

**Why**
- The Select editor previously called `drag_road_segment` and rebuilt the selected highlight every process frame for the entire duration of a segment drag, including while the cursor was stationary. Node dragging already avoided this repeated work.

**Validation**
- User tested the change in Godot: stationary simple segment dragging no longer causes the sustained ~50 FPS drop. Moving drags still incur their expected update cost; broader project performance remains under investigation.


## In progress — [PR 27 (48): `0.01-27-48-PreAlpha` — Write profiler sessions to structured log files]

**What changed**
- Replace repeated multi-line profiler console reports with a timestamped JSON Lines session in `user://performance_logs/`.
- Record session metadata, frame-time and callback distributions, frame-budget misses, rendering counters, memory, and scene object counts at each interval.
- Record road mesh rebuild timings as structured events in the same session file instead of printing them to the console.
- Keep a single console line identifying the generated log path; flush each record so the file remains useful if the game exits unexpectedly.

**Why**
- Structured per-run logs make it possible to compare baseline and optimized builds without copying console output, while avoiding generated files in the Git working tree.

**Validation**
- Static GDScript review only. Godot 4.7.2 runtime validation, log parsing, and profiler capture comparisons remain pending.

## 2026-12-23 — [PR 28 (49): `0.01-28-49-PreAlpha` — Audit and optimize editor update work](https://github.com/waffle58/city_sim/pull/49)

**What changed**
- Skip debug-path geometry generation while the overlay is hidden and force one refresh when it is shown again.
- Avoid rebuilding road-node marker transforms when road revisions change without changing node positions.
- Gate Select-mode hover picking on pointer and road-revision changes, and skip the separate hover-picking pass during active drags.

**Validation**
- Static source review when the PR was opened. The user's subsequent profiler tests did not show a meaningful overall performance improvement; the change remains a small editor-work reduction, not a solution to the broader frame-rate regression.


## In progress — [PR 31 (52): `0.01-31-52-PreAlpha` — Add geometry-defined road markings and refine road materials]

**Scope**
- Replace the current per-lane separator loop with a single dashed center divider for multi-lane carriageways.
- Keep marking geometry in its own batched overlay mesh and reuse the asphalt albedo/ORM maps through a restrained paint shader branch; use muted yellow for the first center divider.
- Implement dormant side-line, crosswalk-stripe, and lane-arrow geometry foundations. Do not place crosswalks or arrows until the intersection system supplies explicit placement/orientation.
- Enable the tested stochastic anti-tiling sampler on concrete as well as asphalt so sidewalks, shoulders, and non-asphalt carriageways receive the same repetition breakup.
- Lift and desaturate concrete slightly to reduce its dark/brown cast.
- Add a dormant shared grayscale wear-mask shader path for future cracks, patches, and edge wear.

**Validation**
- Static source review and Rust build/tests are required. Godot 4.7.2 shader compilation and visual validation of center-line placement, paint tint, sidewalk tiling, and concrete color remain user-side checks.

## 2026-12-27 — [PR #78: Fix performance HUD GDScript parsing](https://github.com/waffle58/city_sim/pull/78)

**What changed**
- Corrected the performance HUD's inherited Node property from `_process_mode` to `process_mode`.
- Explicitly typed the sampled frame-time value as `float` to satisfy warnings-as-errors.

**Why**
- The initial HUD implementation had two GDScript parse blockers under the project's strict warning settings. This correction restores script loading; runtime validation remains part of the user's Godot test.

### PR 11 (80) — `0.03-11-80-PreAlpha`: Shared graphics and world-rendering foundation

**Scope and implementation sequence**
1. Audit current scene lighting, shadows, materials, road/terrain geometry, renderer ownership, and performance behavior.
2. Select replacement lighting and shadow methods based on controlled tests; do not preserve flawed techniques merely for compatibility.
3. Implement and validate a new baseline for directional lighting, ambient/environment contribution, and dynamic shadows before broad renderer migration.
4. Define stable spatial render-region identity, bounds, boundary ownership, and cross-region dependencies.
5. Define renderer-independent owned render-data payloads and revision metadata.
6. Implement safe build/validate/stage/upload/replace/retire lifecycle; preserve the previous valid representation on failed or stale builds.
7. Add dirty-region invalidation and dependency expansion.
8. Separate background-safe CPU preparation from main-thread Godot resource mutation/GPU upload; bound queues and stage expensive uploads when measurements justify it.
9. Establish resource ownership, shared materials, residency/eviction hooks, and bounded working-set behavior.
10. Extend diagnostics for regions, resident meshes, geometry counts, rebuild causes, preparation/upload timings, stale results, and memory estimates.
11. Prove the foundation with a minimal vertical slice and failure/stale-result/local-invalidation tests.

**Architecture constraints**
- Rust remains authoritative for simulation/world data and deterministic geometry inputs; Godot owns scene resources, materials, visibility, and GPU presentation.
- Roads and terrain share spatial identity, lifecycle, resource ownership, and instrumentation, but retain distinct geometry generators.
- Godot Objects/Resources and GPU uploads stay on the main thread unless a specific API is proven safe otherwise.
- This PR establishes the foundation and lighting/shadow baseline. Full road and terrain renderer migration remains PR 12 (81); advanced GI, atmosphere, volumetric clouds, and terrain/material art production remain separate work.

**Validation pending**
- Deep source audit and Godot 4.7.2 runtime inspection.
- Controlled lighting/shadow comparisons at multiple sun elevations, camera distances, and representative road/terrain materials.
- Cargo verification, GDExtension rebuild, Godot parse/scene load, vertical-slice tests, and before/after performance captures.

## Pending PR work

## 2026-12-27 — [PR 10 (79): `0.03-10-79-PreAlpha` — Graphics diagnostics and performance baseline](https://github.com/waffle58/city_sim/pull/79) (merged)

**What changed**
- Enabled Godot viewport render-time measurements and exposed rendering CPU and GPU frame times separately from total frame time, process callbacks, and frame-setup CPU time.
- Kept CPU/GPU utilization and OS process/system memory explicitly unavailable; render time is not utilization.
- Added the F3 diagnostics panel and captured the initial user-reported baseline: 2.38 ms frame time, 311 MB video memory, and 100 MB RAM (RAM source and conditions were not established).
- Followed with a direct-to-master viewport-positioning correction. The user confirmed the HUD works, although some clipping remains and is accepted for now.

**Validation**
- User confirmed the diagnostics HUD works and reported a later baseline of 161 draw calls and 3.95 ms process callbacks. These are user-observed readings, not a controlled benchmark. Repeatable graphics measurements remain part of PR 11 (80).

### PR #78 — `0.03-9-78-PreAlpha`: Fix performance HUD GDScript parsing
**Status: merged in PR #78.**

- Set the inherited Node `process_mode` property rather than the nonexistent `_process_mode` identifier.
- Explicitly type the sampled frame-time value as `float` so strict GDScript warning settings do not reject inference from the typed array's `back()` result.
- Runtime parsing and HUD behavior still require user validation in Godot 4.7.2.



### PR 29 (50): `0.01-29-50-PreAlpha` — Automatic profiling and static performance audit

**Scope**
- Extend the existing JSONL profiler with a fixed-size rolling frame history, automatic spike/sustained-slowdown detection (40 ms single-frame spike; three frames at 20 ms or 3× the slowly learned baseline, with an 8 ms relative-trigger floor), pre/post-trigger flight-recorder captures, an F10 manual capture, and F6 named test-phase markers.
- Keep capture output in `user://performance_logs/`; batch triggered history writes so the profiler does not synchronously serialize the entire history in one frame.
- Gate road placement preview raycasts, snapping, intersection queries, and preview mesh construction on mouse/camera/road/terrain/tool-state changes. Reuse the preview material.
- Reuse selected-node highlight rings and fetch/build node-position lookup data once per refresh/drag instead of repeatedly scanning the bridge buffer.
- Refresh the route overlay only when the simulation advances, and reuse its material rather than recreating it every rendered frame.
- Reduce the prototype FPS label refresh rate; the displayed metric does not need a per-frame UI text assignment.

**Validation**
- Static source review only. Godot 4.7.2 parser/runtime testing and profiler overhead measurements remain required. The custom profiler reports CPU-side timings and rendering counters; use Godot's Visual Profiler for actual GPU timing.


## 2026-12-23 — PR 30 (51): 0.01-30-51-PreAlpha — Shared subsystem profiler and engine research

**What changed**
- Replaced automatic spike-triggered flight recording, F10 captures, F6 markers, and circular history with a shared interval profiler that aggregates explicit GDScript and Rust scope measurements.
- Moved the profiler to an autoload so individual scripts can report their own callback/rebuild timings without depending on a scene-owned profiler node.
- Added Rust thread-local scope aggregation and a bridge drain API. Instrumented simulation ticks, road mutations, terrain chunk mesh generation, and selected bridge data-export calls.
- Added per-script timings for the camera, road renderer, terrain renderer, road editor, and selection editor, plus detailed road/terrain rebuild and drag scopes.
- Retained frame-time percentiles, Godot process/physics/render counters, JSONL interval logging, and road rebuild events.
- Added PERFORMANCE_RESEARCH.md covering Megacity/Bevy, a Rust city renderer, Pocket City 2, Godot profiling/rendering backends, and the engine-choice decision framework.

**Why**
The automatic flight recorder did not attribute time to the scripts and Rust modules doing the work. The shared collector now receives explicit local measurements from each subsystem, making the profiler reusable without putting every measurement in one GDScript or Rust file.

**Validation / limitations**
- Static source changes only. Godot 4.7.2 parsing/runtime behavior and Rust compilation/tests have not yet been run in this environment.
- Rust and GDScript scope timings are inclusive. Parent process scopes include nested rebuild/drag scopes; do not add their totals together.
- Rust thread-local samples are currently collected from the thread that drains the bridge. Work performed on other Rust threads will need its own aggregation/drain strategy if parallel simulation is introduced.
- GPU execution is not measured by these scopes. Use Godot Visual Profiler and compare D3D12 against Vulkan before drawing engine-level conclusions.
- Profiler overhead still needs a controlled enabled/disabled measurement before trusting very short scopes.


## 2026-12-23 — PR 32 (53): Road marking and lane visualization pass

**What changed**
- Disable technical lane/sidewalk debug overlays by default; retain the P toggle.
- Increase paint pigment strength while retaining subtle asphalt-albedo luminance variation; restore shared asphalt normal-map sampling for asphalt, concrete, and paint overlays.
- Add low-density, subdued grey placeholder vehicle blocks along the existing lane center paths. These are visual placeholders only; citizens continue to route on sidewalks.
- Add solid white carriageway edge lines and white dashed internal lane dividers on roads with more than two lanes. Preserve the yellow dashed center separator using a separate batched material surface.
- Keep pedestrian route sampling unchanged; lane geometry remains separate from citizen sidewalk routing.

**Validation**
- Static source review only. Rust compilation/tests and Godot 4.7.2 visual checks remain required. Profile-level marking controls, lane placeholder vehicles, full normal-map restoration, and curb elevation remain in progress for this PR.


## 2026-12-23 — PR 33 (54): Fix road-marking Rust build

**What changed**
- Explicitly type the junction start-clearance value as `f32`, resolving Rust error E0689 when calling `.min(seg.length)`.
- Remove unnecessary parentheses from the sidewalk-width and shoulder-width `if` conditions in the road-profile update bridge.

**Validation**
- Changes directly address the compiler diagnostics reported by `cargo verify`. A fresh `cargo verify` run is still required; no local Rust build was run when preparing this patch.


## In progress — [PR 1 (55): `0.02-1-55-PreAlpha` — Asymmetric one-way roads, configurable markings, and curb geometry](https://github.com/waffle58/city_sim/pull/55)

**What changed**
- Replace the single total-lane layout with left/right lane counts relative to each segment's persistent A-to-B creation direction. Legacy saves retain their old total lane count and are split into directional sides when no explicit counts exist.
- Make zero lanes on one side a valid one-way layout. A-to-B traffic uses the right side and B-to-A uses the left, following US right-hand traffic. Add a profile flip action that swaps the active direction and side-specific roadside features.
- Rebuild road cross-sections, lane center paths, sidewalk paths, and junction outlines from asymmetric left/right extents. Sidewalk routing prefers the right-hand side for travel direction and falls back to the opposite side when only that sidewalk exists.
- Expose center-line and lane-divider styles (none, dashed, solid, solid double) and white/yellow colors, plus edge-line color, per-side sidewalk/shoulder widths, and curb dimensions in the road profile editor.
- Add raised 3D curb geometry and shallow geometric sidewalk expansion joints using the shared concrete PBR maps.
- Add translucent direction arrows for one-way roads while Road mode or debug paths are visible. Hide road-node markers outside those modes.
- Remove the temporary grey ghost-car blocks.
- Increase asphalt texture influence and roughness variation in paint overlays. Lift and neutralize concrete to better match light poured-concrete sidewalks.

**Validation**
- Static source review and added Rust regression tests for asymmetric lane allocation, one-way direction derivation, lane placement, and legacy lane-count migration.
- A local Rust build and Godot 4.7.2 runtime/shader validation were not available in this environment. Run `cargo verify`, then inspect one-way roads in both directions, asymmetric lane counts, markings, curbs, sidewalk joints, and debug visibility in Godot.


## 2026-12-23 — PR 2 (56): Fix Godot 4.7 GDScript type inference

**What changed**
- Explicitly type editor/debug visibility flags as `bool` in the debug-path and road-node scripts.
- Use explicitly typed integer lane-count arithmetic when restoring two-way lane counts in the road profile editor, avoiding Variant inference from `max()`.

**Validation**
- Changes target the exact Godot 4.7.2 parser diagnostics reported after PR #55.
- No Godot editor/runtime parse pass was available when preparing this fix; reopen the project and confirm all three scripts load without parse errors.


## 2026-12-23 — PR 3 (57): Home mode and editor input behavior

**What changed**
- Add a true Home/no-tool mode as the default startup state.
- Make Road (Alt+R), Select (V), and Destruction (B) shortcuts toggle their mode back to Home; Terrain's T shortcut follows the same toggle contract when Terrain is implemented.
- Escape clears an active Select selection or cancels an in-progress Road placement first; when no operation is active, Escape returns to Home.
- Prevent global editor shortcuts from firing while a LineEdit or TextEdit has keyboard focus.
- Restore road-node markers in Select mode while keeping them hidden in Home; debug paths continue to override Home visibility.
- Record the remaining road, sidewalk, curb, material, profile-editor, and validation backlog in `PLANNED_FEATURES.md`.

**Validation**
- Source changes target the reported mode/input behavior. Godot 4.7.2 runtime validation has not been run; test keyboard focus, mode toggles, Escape sequencing, preview visibility, and debug override before merging.


## 2026-12-23 — Planning housekeeping (direct to master; no release PR)

**What changed**
- Reorganized `PLANNED_FEATURES.md` into an authoritative, versioned PR execution roadmap. Every outstanding item from the prior plan is assigned to a future PR or explicitly deferred; detailed historical notes are retained in the archive.
- Established PR 4 (58) as `0.02-4-58-PreAlpha`, focused on profile-editor workflow, safe profile updates/duplication, and complete keyboard-focus handling.
- Added the current human-readable release identifier below `SAVE_VERSION` in `crates/sim/src/save.rs`. This comment is bookkeeping only and does not change the serialized save-format version.
- Corrected the previous plan's literal escaped-newline heading formatting.

**Validation**
- Documentation and comment-only source change. No Rust or Godot runtime behavior changed; no build was run.


## 2026-12-23 — Expanded milestone and terrain roadmap (direct to master; no release PR)

**What changed**
- Added a dedicated 0.04 terrain milestone covering terrain data/persistence, chunked rendering and picking, an actual terrain sculpting tool with undo/redo, terrain materials/painting, road integration, and scalability.
- Expanded the roadmap from 0.03 through 0.09 so the project progresses through substantial multi-PR updates instead of jumping directly to 0.1.
- Assigned parcels/zoning/foundation preparation to 0.05, simulation integrity to 0.06, asset and visual quality to 0.07, unified city editing to 0.08, and a pre-building stabilization gate to 0.09. Kept 0.10 as the genuine building framework milestone.
- Reassigned road editing, persistent IDs, profile portability, and editor polish to a coherent 0.03 sequence.
- Preserved the prior detailed technical archive and explicit deferral list.

**Validation**
- Planning-only change. No runtime code, save schema, or current release version changed. No build was run.


## 2026-12-23 — System-selection research for PR 4–7 and terrain (direct planning update; no release PR)

**What changed**
- Reviewed the current 0.02 PR assignments and added implementation-system recommendations for PR 4 profile editing, PR 5 cross-section geometry, PR 6 material selection, and PR 7 intersection topology/triangulation.
- Confirmed the current profile model already has stable IDs and Rust create/update/delete/assignment APIs; PR 4 should add a UI draft/commit boundary rather than a second profile database.
- Recorded that the current editor uses one outer ScrollContainer and that global mode shortcuts still run in _input(); PR 4 should make GUI-first key handling explicit and include SpinBox's internal LineEdit.
- Recommended a single shared Rust cross-section description and batched ArrayMesh output for PR 5.
- Recommended an explicit stable-ID material registry, separate road/sidewalk material IDs, and deterministic fallback behavior for PR 6.
- Added a triangulator research shortlist and a correctness corpus for PR 7; no triangulation crate is selected or added.
- Clarified the 0.04 terrain architecture: Rust-owned chunked heightfield data/persistence, Godot brush/render/picking presentation, transactional edits, dirty-chunk rebuilds, and undo/redo.

**Validation**
- Planning and source-review change only. No runtime code, save schema, dependencies, or release version changed. No Rust or Godot build was run.


## 2026-12-23 — PR 4 (58): Road profile editor workflow and safe profile editing

**What changed**
- Added a collapsed-by-default profile editor foldout within the existing bounded Road context scroll area. The profile selector and road-placement controls remain available while editing controls are hidden.
- Replaced the ambiguous Save/Duplicate buttons with a confirmation dialog that clearly distinguishes Update Existing (affects all roads sharing the profile ID) from Create Duplicate (leaves existing assignments unchanged).
- Kept profile data and stable IDs authoritative in the existing Rust Roads API; no new profile storage system or dependency was introduced.
- Moved global mode shortcuts to GUI-after-input handling and added a camera movement focus guard so text entry, including SpinBox's internal LineEdit, does not trigger camera WASD/R/F/Q/E movement.
- Scheduled a full editor UI overhaul as a non-priority milestone after terrain foundations in 0.05, with permission to pull it forward if useful. It is a roadmap-only adjustment, not part of this patch's implementation scope.

**Validation**
- Source-level changes reviewed against the existing Rust create/update/assignment APIs. No Godot 4.7.2 runtime or Rust build was run in this environment; profile save choices, dialog behavior, scrolling, and keyboard focus require runtime validation.


## 2026-12-23 — PR 5 (59): Editor panel usability and road-profile creation fixes (merged)

**What changed**
- Added unique-name generation for duplicated road profiles so an existing name collision does not cause the Rust profile creation API to reject an otherwise valid duplicate.
- Added a `+ Create New` action to the Road profile dropdown. It creates a new profile from the current editor draft and selects it without changing existing road assignments. Long profile/category names are shortened in the dropdown to keep the popup compact.
- Made both profile-save decisions explicitly hide the confirmation dialog.
- Reduced the toolbar footprint and converted the context panel into a smaller, draggable window with viewport-edge clamping and small-window sizing.
- Kept the existing single ScrollContainer so mouse-wheel scrolling is handled within the compact panel, leaving the world viewport available elsewhere.
- Deferred resizing and the full editor redesign to 0.05.

**Validation**
- Source-level changes reviewed against the existing bridge `create_road_profile` and `update_road_profile` APIs. No Godot 4.7.2 runtime or Rust build was run in this environment. Runtime validation remains required for profile-name collisions, dropdown creation, dialog dismissal, dragging/clamping, and mouse-wheel routing.


## 2026-12-24 — [PR 6 (60): `0.02-6-60-PreAlpha` — CanvasLayer UI coordinate API correction](https://github.com/waffle58/city_sim/pull/60) (merged)

**What changed**
- Replaced root-script calls to `get_viewport_rect()` with `get_viewport().get_visible_rect().size`, since the script extends `CanvasLayer`, not `Control`.
- Replaced root-script calls to `get_global_mouse_position()` with `context_panel.get_global_mouse_position()`, using the panel Control as the coordinate owner.
- Preserved the compact draggable panel and viewport clamping behavior.

**Validation**
- Source inspection confirms the invalid root calls were replaced with the correct viewport and Control-owned mouse-coordinate APIs. Godot 4.7.2 parsing and runtime dragging still require confirmation in the user's environment; no local Godot runtime was run.


## 2026-12-25 — Road/terrain edge integration planning (direct roadmap update; no release PR)

**What changed**
- Expanded PR 7's road cross-section design to distinguish road vertical datum, curb geometry, and the future terrain-to-curb transition.
- Set the intended at-grade default: road close to local ground level, with a subtle terrain rise toward the curb that does not produce a visible gameplay-distance berm or exposed road underside.
- Reserved independently configurable edge treatments (for example dirt, gravel, sand, soil/grass, or patched asphalt) and separated future road height-above-ground controls from road elevation/grade.
- Deferred authoritative terrain shaping to the 0.04 road/terrain integration work; PR 7 may establish reference geometry/contracts but must not substitute a mesh skirt for terrain deformation.

**Validation**
- Planning-only update based on the current Rust-owned road profile/cross-section and terrain edit-source architecture. No runtime code, save schema, dependencies, or release version changed.

## 2026-12-26 — [PR 7 (61): `0.02-7-61-PreAlpha` — Road cross-section and sidewalk geometry corrections](https://github.com/waffle58/city_sim/pull/61) (in progress)

**What changed**
- Added a Rust-owned ordered per-side road cross-section description so carriageway, shoulder, curb, and sidewalk boundaries share one set of signed lateral offsets.
- Reworked curb generation into a swept bevel profile and applied bounded miter frames to road strips, markings, curbs, and sidewalk end caps to reduce spikes at tight bends.
- Added separate sidewalk end-cap geometry and a dedicated untextured cap material while retaining the batched ArrayMesh path.
- Routed sidewalk expansion joints through the same cross-section boundaries so they span the actual sidewalk width on asymmetric profiles.

**Validation**
- Added Rust unit tests for signed cross-section ordering, asymmetric widths, one-way profiles, and zero-width sidewalks. `cargo verify`, Godot project refresh, and manual Godot geometry checks are pending user-side validation. This PR does not modify the save schema; the human-readable release stamp is advanced to `0.02-7-61-PreAlpha`.

## 2026-12-26 — PR 7 visual rework: curb ramp and dedicated sidewalk material

The first PR 7 geometry pass did not create a sufficiently visible curb transition: its bevel was capped at 4.5 cm and occupied only one quarter of the configured curb width, leaving most of the rise effectively vertical. Replaced that profile with a continuous ramp across the full curb width (the default 15 cm width and 15 cm rise form a 45-degree slope).

Sidewalk top meshes are now emitted into their own surface batch and use a dedicated concrete material rather than sharing the shoulder/curb material. This lets the sidewalk use a smaller world-space texture tile and a lighter neutral albedo response without changing shoulder/curb appearance. Sidewalk expansion joints use a darker duplicate of that material; vertical end caps use a solid neutral concrete material so world-XZ projection cannot stretch the texture across their vertical faces. The terrain-to-curb transition remains separate and is still deferred to the terrain milestone.

## 2026-12-26 — [PR 62: `0.02-7-62-PreAlpha` — Sidewalk and curb visual correction](https://github.com/waffle58/city_sim/pull/62) (in progress)

**Why this follow-up exists**
The first PR 7 implementation was merged, but the initial Godot visual review showed that the curb bevel was too narrow to read as a real transition and that the sidewalk shared an overly dark, oversized world-space concrete material.

**What changed**
- Replaced the tiny chamfer with a continuous curb ramp across the full configured curb width. The default 0.15 m width and 0.15 m rise now create a 45-degree transition.
- Split sidewalk top geometry into its own batched surface and added a dedicated lighter concrete material with a 2 m world-space tile and reduced normal strength.
- Kept joints on a slightly darker sidewalk-material duplicate and vertical end caps on a solid neutral material to avoid world-XZ texture stretching on vertical faces.
- Documented the revised geometry/material acceptance criteria in `PLANNED_FEATURES.md`.

**Validation**
`cargo verify`, Godot project refresh/GDExtension rebuild, and manual Godot inspection are pending. This follow-up does not change the save schema; the human-readable release stamp advances to `0.02-7-62-PreAlpha`.

## 2026-12-26 — [PR 63: `0.02-8-63-PreAlpha` — Sidewalk material lighting isolation](https://github.com/waffle58/city_sim/pull/63) (merged)

**Investigation**
- The sidewalk top uses the shared ShaderMaterial, while the bright vertical end caps use a plain StandardMaterial3D; they therefore do not share the same lighting or texture path.
- Road mesh batches provide vertex positions, normals, UVs, and indices, but no tangent array. The shader samples a tangent-space normal map using world-XZ-projected texture coordinates, while mesh UVs are road-distance/lateral coordinates. Those bases do not match, so the sidewalk normal-map response is not trustworthy.
- The sidewalk shader also applies the ORM red channel as ambient occlusion. The current placeholder packed map has not yet been independently validated, so AO may be darkening the top even if its albedo is bright.

**Changes**
- Added independent `use_normal_map` and `use_ao_map` shader controls.
- Disabled both normal mapping and AO for the sidewalk material while the two channels are investigated.
- Sidewalk top geometry uses the exact same concrete ShaderMaterial resource as curb/shoulder concrete. Both surfaces therefore share the same albedo, ORM, normal texture references, world tile size, tint, and shader settings; replacing the concrete source maps updates both together.
- Expansion joints use a lightly tinted duplicate of the concrete material; vertical end caps remain solid neutral to avoid unsuitable world-XZ projection on vertical faces.
- Removed the obsolete separate sidewalk material resource and documented the shared material contract.
- Added the later circular/quarter-round curb profile to the roadmap. The current working ramp remains in place until the material and geometry are validated independently.

**Validation**
`cargo verify`, Godot project refresh/GDExtension rebuild, and manual comparison of sidewalk top versus end-cap brightness are pending. This is a renderer/material-only change; no save schema changes.

## 2026-12-26 — Direct master update: directional brushed concrete and sidewalk joint removal

No PR was opened for this non-breaking renderer/material follow-up. PR 63 is already merged in GitHub history; its useful material-diagnostic features remain in the code and are extended here.

**Material and mapping**
- Retained the independent `use_normal_map` and `use_ao_map` shader controls and kept both disabled for the shared concrete material while the normal-map basis and packed AO channel remain unaudited.
- Sidewalk tops continue to use the exact same concrete ShaderMaterial and source maps as curb/shoulder concrete.
- Added a mesh-UV mapping option to the shared shader. The concrete material now uses road-aligned UVs measured in metres at the source texture's 2 m × 2 m scale.
- Disabled stochastic tiling/rotation for directional brushed concrete so its horizontal brush strokes do not randomly rotate.
- Sidewalk top UV axes are swapped so the texture's horizontal brush strokes run across the sidewalk width, perpendicular to pedestrian travel. Curb and shoulder brush strokes remain aligned along the road.

**Sidewalk joints**
- Removed the generated sidewalk expansion-joint bands and their material batch from the Rust bridge output and Godot road renderer.
- This is intentional, not a loss of cross-section support. Joints will return later as a separate feature using a dedicated joint texture or authored geometry.

**Validation**
`cargo verify`, Godot project refresh/GDExtension rebuild, and manual visual validation are pending. Inspect straight and curved roads, both sidewalk sides, curb ramps, shoulders, and texture continuity at segment ends/intersections. Confirm the 2 m × 2 m tile scale and brush direction; confirm no sidewalk joint lines remain and road markings are unchanged. No save schema changed; the human-readable version stamp remains `0.02-8-63-PreAlpha` because this was a direct non-PR master update.

## 2026-12-26 — Concrete material resource conflict identified

A previous cleanup removed redundant stochastic-tiling overrides, but a later merge left literal Git conflict markers in `material.tres`. Godot cannot parse that resource, which prevents the road material from loading. The next repair is isolated to the material resource and its release bookkeeping; it preserves the directional mesh-UV setup already present in the shader and bridge.

## 2026-12-26 — [PR #64: `0.02-9-64-PreAlpha` — Resolve concrete material merge conflict and parse failure](https://github.com/waffle58/city_sim/pull/64) (merged)

**What changed**
- Replaced the conflicted concrete material resource with a clean, valid ShaderMaterial definition and removed all conflict markers.
- Preserved 2 m × 2 m metric mesh UV mapping for directional brushed concrete, with stochastic tiling left disabled by the shader default.
- Kept normal mapping and AO disabled pending the texture-basis and packed-channel audit.
- Removed stale UIDs from the ORM and normal texture references while retaining their resource paths, avoiding invalid-UID warnings.
- Left the existing Rust road mesh UV orientation and sidewalk-joint removal untouched.

**Validation**
The repository diff is checked for conflict markers and resource-setting consistency. `cargo verify`, Godot project refresh/GDExtension rebuild, scene loading, and manual road-material inspection remain pending user-side validation.

## 2026-12-27 — [PR #65: `0.02-10-65-PreAlpha` — Bind the concrete albedo texture](https://github.com/waffle58/city_sim/pull/65) (merged)

**Cause**
The concrete ShaderMaterial defined the shader and bound the ORM and normal maps, but never assigned the shader's `albedo_texture` uniform. That sampler has a white fallback hint, so the shader rendered a solid white surface instead of the brushed-concrete image.

**Fix**
- Added an explicit external resource reference to `concrete/default/albedo.png`.
- Bound it to `shader_parameter/albedo_texture`.
- Preserved the existing metric mesh-UV mapping, 2 m × 2 m tile scale, and normal/AO disablement.

**Validation**
Repository inspection confirms the albedo asset exists and the ShaderMaterial now binds it explicitly. Godot project refresh, scene/material loading, and visual verification remain pending.


## 2026-12-27 — [PR #66: `0.02-11-66-PreAlpha` — Neutral concrete brightness and lighting priority](https://github.com/waffle58/city_sim/pull/66) (merged)

**What changed**
- Removed the warm per-channel concrete tint and replaced it with a neutral RGB lift (`Vector3(1.35, 1.35, 1.35)`) so brightness increases without pushing the texture toward brown.
- Reduced albedo desaturation from 0.16 to 0.08 to retain more of the source texture's natural color.
- Elevated baseline lighting and material calibration to a high-priority planned milestone (PR 12/67), ahead of topology-aware intersections (PR 13/68).

**Validation**
The material and project bookkeeping are updated. Godot refresh, material reload, and side-by-side visual inspection remain pending; the neutral multiplier is an initial tuning value and should be judged in the running scene. `cargo verify`, GDExtension rebuild, and manual Godot validation have not been run here.


## 2026-12-27 — [PR #67: `0.02-12-67-PreAlpha` — Baseline lighting, PBR calibration, and graphics controls](https://github.com/waffle58/city_sim/pull/67) (merged)

**What changed**
- Switched ambient illumination from a constant color to the procedural sky.
- Enabled one directional sun with two-split PSSM shadows and a 150 m initial shadow distance.
- Enabled conservative SSAO and subtle depth fog as independently toggleable scene effects.
- Added a compact Graphics toolbar panel with independent live checkboxes for sunlight, shadows, sky ambient, SSAO, fog, and tone mapping. All are enabled by default.
- Added a sunrise-to-sunset sun slider using a generic fixed-tilt path; the sun remains above the horizon. Geographic sun positioning and night lighting remain deferred.
- Updated the roadmap to include the toolbar debugging controls and sun path in this lighting milestone.

**Validation**
Repository changes are committed on the PR branch. Godot 4.7.2 scene parsing, editor interaction, visual calibration, cargo verify, GDExtension rebuild, and RX 580 performance measurements remain pending.


## 2026-12-26 — [PR #68: `0.02-13-68-PreAlpha` — Correct ambient lighting and remove depth fog](https://github.com/waffle58/city_sim/pull/68) (merged)

**What changed**
- Corrected the scene's ambient-light source from `AMBIENT_SOURCE_DISABLED` (serialized value 3) to `AMBIENT_SOURCE_SKY` (serialized value 2), so the existing procedural sky contributes ambient illumination.
- Removed depth fog from the environment and Graphics panel rather than retaining an effect that the user found visually unacceptable.
- Kept the existing directional light, two-split PSSM shadows, SSAO, tone mapping, blue procedural sky, and daylight slider unchanged. This keeps the correction narrow and avoids introducing new lighting techniques before the baseline is behaving correctly.
- Added a deferred research note for directional-light and shadow optimization, including GPU-focused benchmarking and a separate look at Rust-side supporting calculations. No custom CPU lighting or software shadow renderer is proposed.

**Validation**
The change is based on the user's Godot 4.7.2 test feedback and source inspection of the ambient enum value. The follow-up has not yet been tested in Godot. `cargo verify`, GDExtension rebuild, Godot project refresh, and manual visual/performance validation remain pending.


## 2026-12-26 — [PR #69: `0.03-1-69-PreAlpha` — Initial directional lighting baseline](https://github.com/waffle58/city_sim/pull/69) (merged)

**What changed**
- Changed the terrain material culling mode based on an incomplete winding test; user testing showed the terrain was culled from above. PR #70 restores the previously validated setting.
- Added a Rust regression test for normal/winding agreement; PR #70 narrows this to checking upward normals only because it did not establish Godot rasterizer winding.
- Added a reversible neutral-material lighting diagnostic to the Graphics panel, applying a plain, fully lit StandardMaterial3D to both road and terrain and showing a temporary 4 m shadow-casting pillar so lighting can be isolated from texture and normal-map behavior.
- Made the diagnostic override persist when terrain chunks are rebuilt.
- Explicitly set a stronger directional daylight baseline and restrained sky ambient fill; the existing GPU-native Forward+ PBR and two-split PSSM approach remains in place.
- Documented the lighting method and deferred advanced shadow research in the roadmap. The prior 0.03+ milestones move forward one update so graphics can be a coherent foundation of its own.

**Validation**
Repository changes are committed on the PR branch. `cargo verify`, GDExtension rebuild, Godot 4.7.2 project refresh, scene/script parsing, neutral-material visual diagnosis, sun-position testing, geometric shadow inspection, and RX 580 performance captures have not been run here. These remain required before merge.


## 2026-12-26 — [PR #70: `0.03-2-70-PreAlpha` — Terrain visibility correction and lighting diagnostics](https://github.com/waffle58/city_sim/pull/70) (merged)

**What changed**
- Restored the terrain material's previously validated back-face culling setting so terrain renders from above.
- Replaced the misleading terrain winding assertion with a focused test that flat terrain vertex normals point upward.
- Added a primitive BoxMesh test rig, material selector, and optional city isolation. User testing found that the cube did not appear and did not provide a useful road-surface lighting test; PR #71 removes the rig and returns the road/terrain to the center of material validation.

**Code-audit findings**
- Road bridge strip geometry currently hardcodes upward normals even when the road follows a grade.
- Generated road meshes provide no tangent array despite the asphalt material using a tangent-space normal map.
- Asphalt uses world-XZ material projection while concrete uses mesh UVs. The former is specialized for near-horizontal surfaces and must not be treated as a general-purpose projection.
- These are recorded as the next geometry/material integration work; the test rig provides a stable way to distinguish primitive/material behavior from generated road and terrain behavior.

**Validation**
Repository changes are committed on the PR branch. `cargo verify`, GDExtension rebuild, Godot 4.7.2 project refresh, GDScript parsing, material-selector interaction, terrain visibility, test-cube lighting/shadows, and isolation restore behavior were not validated. The user confirmed terrain is visible from above, but the cube did not appear and lighting remained unchanged.


## 2026-12-26 — [PR #71: `0.03-3-71-PreAlpha` — Road material maps and geometry integration](https://github.com/waffle58/city_sim/pull/71) (merged)

**What changed**
- Removed the primitive developer cube, material selector, and city-isolation controls. The generated road and terrain remain the actual rendering test surfaces.
- Kept the small reversible neutral-material override only as a secondary diagnostic on generated road and terrain.
- Corrected road-strip vertex normals using the grade along the road centerline instead of assigning a flat upward normal to every vertex.
- Applied matching graded normals to generated road-marking strips.
- Authored asphalt UVs in world-XZ coordinates and kept concrete/sidewalk UVs road-aligned and metric. The shared road shader now samples the mesh UVs so the material's projection and generated tangent basis use the same coordinate system.
- Generate tangent bases with Godot's SurfaceTool from each generated surface's actual normals and UVs. Surfaces with missing/mismatched attributes fall back to ordinary mesh construction with a warning.
- Enabled the existing concrete normal and AO maps with a restrained normal strength. Asphalt and marking material resources explicitly select mesh UVs; the existing albedo, normal, and ORM maps remain the base material set.

**Material map contract**
- Albedo is sampled as color data (sRGB via the shader's `source_color` hint).
- Normal maps use Godot's normal-map hint and tangent-space sampling.
- ORM remains linear data with R=ambient occlusion, G=roughness, and B=metallic.
- Asphalt/markings use world-XZ UVs for continuity. Concrete uses road-aligned metric UVs for directional brushing.
- Detail albedo and detail normal layers are deferred to a high-priority follow-up. Height/displacement/parallax and extra wear textures remain out of scope until the base material path works.

**Validation**
Repository changes are committed on the PR branch. `cargo verify`, GDExtension rebuild, Godot 4.7.2 project refresh, script/shader parsing, material-map visual checks, graded-road shading, geometric shadows, and GPU frame-time comparisons have not been run here.


## 2026-12-26 — [PR #72: `0.03-4-72-PreAlpha` — Face-culling investigation and lighting baseline](https://github.com/waffle58/city_sim/pull/72) (merged; reverted by PR #73)

**What changed**
- Investigated terrain and road face culling as a possible contributor to the dim/muddy lighting.
- The attempted road back-face-culling change made the road disappear under its normal materials during user testing. The culling experiment was reverted in PR #73.
- Current road shader remains `cull_disabled`; terrain remains on its previously validated material culling setting. Do not re-enable road back-face culling until every generated surface family has verified winding.
- Confirmed the sun's local `-Z` emission direction and slider rotation sign. No arbitrary sun-energy, ambient-energy, or exposure increase was made.
- Compared the current Forward+ PBR path with the official Godot 4.7 lighting and material demo approaches. Direct-light response and the sky/ambient baseline remain unresolved.

**Validation**
- User testing confirmed terrain renders again with its ordinary material after the culling rollback; this does not validate terrain normal-map detail.
- The scene remains dim/muddy under ordinary materials. Direct-light contribution and geometric shadows still need a controlled comparison.
- No local `cargo verify`, Godot project refresh, GDExtension rebuild, shader parsing, or GPU benchmark was run for this PR.


## 2026-12-26 — [PR #73: `0.03-4-73-PreAlpha` — Revert face-culling changes](https://github.com/waffle58/city_sim/pull/73) (merged)

**What changed**
- Reverted PR #72's terrain and road face-culling changes after user testing exposed a road-visibility regression.
- Restored the road shader to `cull_disabled` and the terrain material to its previously validated culling mode.
- Kept the lighting energy, ambient settings, exposure, and sun direction unchanged. The revert restores visibility; it does not resolve the dim/muddy lighting.

**Validation**
- The user confirmed terrain was visible again with its ordinary green material and the overall scene returned to its previous dim/muddy appearance.
- The road's ordinary-material visibility was restored. The direct-lighting issue remains open.


## 2026-12-26 — [PR #74: `0.03-5-74-PreAlpha` — Native PBR road-lighting comparison](https://github.com/waffle58/city_sim/pull/74) (merged)

**What changed**
- Added a Graphics-panel toggle that temporarily applies a neutral, untextured native `StandardMaterial3D` override to the generated road mesh only.
- Kept the road geometry, terrain material, camera, environment, ambient source, exposure, sun, and shadows unchanged during the comparison.
- The user tested the comparison and reported no meaningful visual change. The diagnostic did not identify or resolve the lighting issue.
- This comparison has been superseded by the corrective geometry and lighting work in PR #75.

**Validation**
- The user confirmed the toggle affected only the road and did not break the scene.
- The native material comparison did not produce a useful lighting improvement.
- The corrective PR #75 replaces this diagnostic rather than retaining it as a permanent Graphics-panel feature.


## 2026-12-26 — [PR #75: `0.03-6-75-PreAlpha` — Road winding, culling, and lighting baseline correction](https://github.com/waffle58/city_sim/pull/75) (merged)

**What changed**
- Corrected Godot front-face winding in generated road strips, markings, arrows, curb strips, sidewalk end caps, junction fans, and road-preview geometry.
- Corrected terrain chunk triangle winding and added checks for full-resolution, LOD2, and LOD4 index buffers while separately verifying upward-facing vertex normals.
- Enabled back-face culling for the shared opaque road shader and terrain material after correcting their generated front-face orientation.
- Applied the external patch's candidate material calibration: darker asphalt tint and brighter, more neutral concrete.
- Removed the ineffective neutral road-material comparison toggle.
- Raised procedural sky energy and reduced directional sun energy. The scene's serialized ambient source is `3` (`AMBIENT_SOURCE_SKY`); sky ambient is enabled by default. The earlier PR description/roadmap wording that treated value 3 as disabled was inaccurate. With the default sky contribution of 1.0, the separate ambient color/energy values are not the active sky-light contribution.
- Kept terrain texture/noise work deferred.

**Validation**
- The user reports that the scene is now substantially brighter. Grass may need later material tuning, and the road's slight floating clearance creates a visible shadow gap; that is a road/terrain integration issue, not a shadow-map setting.
- The user also reports that shadow behavior still looks unusual and wants a repeatable geometric caster for further testing.
- Local `cargo verify`, Rust tests, Godot project refresh, GDExtension rebuild, and engine-side parsing were not run as part of the repository change.


## 2026-12-26 — [PR #76: `0.03-7-76-PreAlpha` — Shadow test tools and PSSM controls](https://github.com/waffle58/city_sim/pull/76) (merged)

**What changed**
- Added a small editor-only shadow probe tool with a 2 m cube that can be placed on terrain from the Editor tools panel.
- Added asphalt, concrete, and neutral-grey material choices. The preview is a translucent cyan cube that follows terrain picking; it does not cast a shadow. Placed cubes cast shadows.
- Added a clear button. Test cubes are temporary and are not written to city saves.
- Added Graphics-panel controls for directional shadow maximum distance and the near PSSM split fraction. These are live tuning controls; the scene defaults are not changed by this PR.
- Kept the existing two-split PSSM renderer and current shadow settings as the baseline. This PR adds a repeatable way to inspect near/far behavior rather than guessing at new defaults.

**Shadow-distance research**
- Godot's directional shadow maximum distance bounds the camera range covered by shadow maps; increasing it reduces shadow detail and increases the set of objects included in shadow rendering.
- PSSM splits distribute shadow-map coverage between near and far camera ranges. Large objects may be rendered once per split for shadowing, so more cascades are not automatically cheaper.
- Geometry LOD and visibility-range/HLOD are separate scene-geometry optimizations. They should be introduced with matching simplified shadow representations or deliberate shadow-caster policies, then measured for popping and cost. Do not indiscriminately disable distant shadows or globally hide distant geometry.

**Validation**
- Not run here: `cargo verify`, Rust tests, Godot 4.7.2 project refresh, GDExtension rebuild, GDScript/resource parsing, or in-engine placement/shadow tests.
- User testing should place several probes at increasing camera distances, inspect shadow sharpness and fade/cutoff while changing max distance and the near split, and repeat at morning/noon/evening. Also verify the preview never casts a shadow, placed probes do, UI clicks do not place cubes, Escape exits placement, and Clear removes all probes.


## Pending PR work

### PR #78 — `0.03-9-78-PreAlpha`: Fix performance HUD GDScript parsing

- Set the inherited Node `process_mode` property rather than the nonexistent `_process_mode` identifier.
- Explicitly type the sampled frame-time value as `float` so strict GDScript warning settings do not reject inference from the typed array's `back()` result.
- This is a compile-blocker correction only; it does not expand telemetry scope or claim runtime validation.

**Validation pending**
- Reimport the project in Godot 4.7.2 and confirm the autoload parses and starts.
- Confirm F3 toggles the HUD and the frame-time value updates.

### PR #77 — `0.03-8-77-PreAlpha`: In-game performance HUD and measurement foundation

**Status: merged in PR #77.**

**Current implementation**
- Reworked the existing `PerformanceMonitor` autoload into a compact top-right in-game HUD, toggleable with F3.
- Added FPS, sampled frame time, rolling frame-time p95/max, process/physics callback timings, draw calls, visible render objects, primitives, engine-tracked memory, and Godot-reported video memory.
- Retained detailed GDScript/Rust scope aggregation and JSONL reports as opt-in developer diagnostics. Console reporting and file logging are disabled by default.
- Explicitly labels system/process CPU, GPU utilization, GPU frame time, system RAM, and process resident memory unavailable until a reliable telemetry backend is selected. These values are not inferred from engine counters.
- Drains the Rust profiling sample queue at the report cadence even when detailed reporting is disabled, preventing dormant samples from accumulating.

**Audit findings**
- The project already had a Godot autoload, frame-time percentile calculation, engine render counters, per-script scope callsites, Rust bridge scope samples, and road rebuild event metrics.
- The previous monitor printed detailed reports every five seconds and enabled JSONL logging by default.
- Godot's current portable project API does not provide the requested cross-platform CPU utilization, GPU utilization, or process resident-set readings. This PR does not add a platform-specific telemetry dependency; the HUD marks those readings unavailable rather than presenting guesses.
- Engine static memory and video-memory counters are retained with their actual meanings and are not relabeled as process RSS or GPU utilization.

**Validation pending**
- Run the project in Godot 4.7.2 and check script parsing, HUD placement, F3 toggle behavior, and focus/input interaction.
- Compare FPS/frame time and callback counters against the Godot debugger.
- Measure HUD overhead enabled versus hidden and verify default startup produces no profiler console spam or JSONL file.
- Verify opt-in detailed scopes and JSONL logging separately.

### PR 12 (81) — `0.03-12-81-PreAlpha`: Shadow, graphics, renderer, and editor usability overhaul

**Status: draft / implementation not yet validated.**

Directional shadows are the highest-priority visual objective. This milestone combines controlled lighting/shadow replacement, shared renderer infrastructure, road/terrain migration, and the agreed editor usability fixes.

**Graphics and lighting**
- Build a repeatable shadow calibration rig with a fixed ground plane, varied caster sizes/heights, near/far markers, and deterministic sun/camera presets.
- Compare two- and four-split built-in PSSM, cascade stability/distribution, blending/fade, shadow distance, bias/normal bias, pancake behavior, and supported PCF/PCSS filtering.
- Select and validate the best measured supported configuration; do not assume four splits or a particular filter wins.
- Tune sky-derived ambient contribution and direct sunlight against neutral PBR calibration materials; retain Godot Forward+ and native PBR.
- Validate ORM/AO channels, normal-map imports, UV/tangent bases, SSAO, and stochastic versus conventional road texturing.
- No VSM, custom SDSM, custom RenderingDevice renderer, hardware ray tracing, or expensive real-time GI baseline.

**Shared renderer and migration**
- Define shared spatial render-region identity, bounds, boundary ownership, dependencies, owned geometry payloads, and revision metadata.
- Implement safe build/validate/stage/upload/replace/retire behavior, preserving the previous valid mesh after failed, invalid, or stale builds.
- Add dirty-region invalidation, bounded queues, and explicit background-safe CPU preparation/main-thread Godot upload boundaries.
- Migrate road and terrain rendering onto shared lifecycle, ownership, residency hooks, and diagnostics while retaining specialized geometry generators.
- Replace network-wide road rebuilds with spatially bounded updates; preserve terrain chunk revisions and LOD behavior.
- Instrument regions, resident meshes, geometry counts, rebuild reasons, preparation/upload timings, queue depth, stale results, and memory estimates.

**Editor usability**
- Arrange Save and Sprinkle controls horizontally in the top toolbar.
- Move the ghost-cube adder into a dedicated Debug toolbar tab.
- Make the movable Editor Tools window fit the viewport and collapse to a compact empty state when nothing is selected.

**Validation**
- Controlled shadow captures across sun elevations and camera distances, including cascade transitions, fade, acne, peter-panning, and dynamic casters.
- Repeatable frame-time and render CPU/GPU comparisons at fixed scene/resolution, including RX 580 measurements.
- Verify local invalidation, stale-result rejection, failure retention, boundary ownership, safe retirement, and road/terrain save/load behavior.
- Verify editor interactions at standard and constrained viewport sizes.
- Run cargo verification/tests, rebuild the GDExtension, and validate Godot 4.7.2 loading.
- No visual or performance improvement is claimed until runtime validation is complete.


### PR 13 (83) — `0.03-13-83-PreAlpha`: CPU SunField directional-shadow foundation

**Status: merged; intentionally not runtime-validated.** PR 83 establishes the renderer-independent CPU data structure only. Its diagonal accuracy warning remains open; merging did not certify the recurrence or authorize renderer integration.

- Add a renderer-independent Rust height-field representation that computes a directional shadow-ceiling map from sampled world heights.
- Sweep along the dominant horizontal sun axis, using a major-axis work layout to keep the dependency direction contiguous in memory; export the result in row-major order.
- Expose the core through the simulation crate without adding it to save data or changing simulation tick behavior.
- Add deterministic tests for flat fields, cardinal and diagonal sun directions, obstacle shadow projection, input validation, and world-space sampling.
- Keep the existing Godot PSSM path unchanged. This is an experimental alternative, not yet the production shadow renderer.

**Validation pending**
- Run `cargo verify` and focused SunField tests.
- Compare the sweep against an independent ray-march reference across randomized height fields and sun angles; quantify disagreement before accepting the approximation.
- Benchmark 1024² and 2048² fields on target hardware, including both major-axis layouts.
- No worker-thread, incremental-update, soft-shadow, ring, texture-upload, GPU, or in-engine performance claim is included in this first slice.
- **Early correctness warning:** a separate numerical probe of the current recurrence (Python translation, not a Rust build/test) showed roughly 3–7.5% binary shadow disagreement against a ray-march reference on synthetic block scenes at diagonal sun angles. This is above the external prototype's reported sub-0.6% result. Treat the current diagonal sweep as unaccepted until the discrepancy is understood and reduced.


### PR 14 (84) — `0.03-14-84-PreAlpha`: Continuous-sun SunField supplement and benchmark plan

**Status: design/benchmark supplement; no renderer integration or production-lighting changes.**

- Separate geometry invalidation from sun-direction evaluation: static geometry can remain cached while its directional shadow solution changes continuously.
- Compare three candidates before selecting an implementation: azimuth-binned horizon fields with continuous elevation evaluation; a GPU-computed current-direction field; and a hybrid retaining PSSM for near/complex geometry while using coarse SunField data for distant terrain.
- Document interpolation failure modes, including angular-bin light leaks, over-shadowing, and shadow-boundary distortion. No candidate is approved solely from theoretical cost.
- Define independent CPU correctness, CPU scaling, GPU/rendering, and end-to-end benchmarks. Include false-lit and false-shadow rates against an independent ray-march reference, not only aggregate cell disagreement.
- Add world-extent tests at 512 m, 2 km, 16 km, and 80 km, with both fixed-cell-size and fixed-cell-count sweeps. A larger flat receiver plane is a GPU/shadow-coverage test, not by itself a representative SunField workload.
- Keep the existing PSSM path and settings unchanged. Do not add worker scheduling, GPU uploads, ring residency, terrain rasterization, or production shader selection in this supplement.
- Update `save.rs` version comment to `0.03-14-84-PreAlpha`; no serialized save schema change.


## 2026-12-27 — [PR #85: Hybrid PSSM + SunField rendering](https://github.com/waffle58/city_sim/pull/85)

**Status: merged.** This PR established the hybrid implementation scope and validation gates; implementation continues in PR #87.

- Begin the integrated hybrid shadow implementation following the clean PR #84 benchmark run reported by the project owner. The run was comparable to the preceding baseline; exact timings are not recorded here because the numeric results were not supplied in the repository update.
- Keep Godot PSSM for detailed, dynamic, and complex mesh shadows while introducing SunField for broad static terrain occlusion.
- Require independent ray-march correctness validation, including diagonal sun directions, before using SunField output for production composition.
- Plan bounded terrain-field generation, continuous-sun updates, main-thread GPU resource uploads, debug modes, and a PSSM fallback.
- Include the outstanding performance-HUD/FPS layout correction: preserve the FPS metrics and F3 toggle while preventing clipping and overlap with editor UI.
- Benchmark the combined renderer against PSSM-only with separate CPU, GPU, upload, memory, and visual-error measurements. No performance win is claimed at PR creation.


## 2026-12-27 — PR #87: Hybrid SunField terrain integration

**Status: implementation in progress.**

- Added a Rust bridge method to build a SunField from the current terrain height grid and current site/building footprints.
- Added a terrain spatial shader that samples the uploaded ceiling field and blends broad terrain shadows beyond the near PSSM region; PSSM remains enabled for detailed/complex scene geometry.
- Added a graphics-panel SunField toggle/status, deterministic 15-caster benchmark layout, and viewport-constrained scrollable performance HUD.
- The initial synchronous rebuild has been replaced by a dedicated worker sweep. Snapshot extraction/rasterization and full texture upload remain main-thread work; incremental invalidation, multi-resolution rings, and bounded upload scheduling remain outstanding.
- No Cargo build, Godot load, runtime visual validation, or target-hardware benchmark is claimed in this commit.


### PR #87 follow-up — asynchronous SunField generation

- Added a dedicated Rust worker thread. The Godot bridge snapshots terrain heights and site footprints into owned plain Rust data on the main thread, then sends that snapshot to the worker; no live `Sim` or Godot object is shared with the worker.
- The worker performs `SunField::new` and the directional sweep, then returns an owned ceiling buffer plus request and geometry metadata.
- Godot polls results and creates/updates `ImageTexture` on the main thread only. One request may be outstanding at a time; completed results are checked against request IDs, world revisions, and the latest sun direction; stale results are discarded and the last valid texture remains active while a new field is being computed or if a build fails.
- The rendered sun remains continuous; field requests remain throttled and may complete later. Snapshot copying/rasterization and the full texture upload are still main-thread costs and must be profiled separately.
- No compilation, Godot runtime, thread stress, or RX 580 validation is claimed yet.


## 2026-12-27 — PR #88: SunField caster integration and PSSM calibration

**Status: implementation in progress.**

- Replaced the generic Directional shadows graphics control with an explicitly named PSSM toggle. PSSM uses a fixed two-split configuration (140 m maximum distance, 12% near split, 80% fade start); user-facing cascade tuning sliders have been removed.
- Connected PSSM enable/disable state to the terrain shader. With PSSM disabled, SunField's terrain contribution is forced to full weight so the diagnostic does not accidentally fade all SunField shadows out near the camera. With both enabled, SunField blends in across the 105–140 m transition.
- Added a bridge input for session-only box casters and sampled road-surface points. The deterministic benchmark cubes and manually placed shadow-test cubes are registered as actual SunField height occluders. The road renderer submits tessellated asphalt, concrete, and sidewalk surface vertices; external-caster revisions trigger SunField rebuilds.
- Buildings/sites continue to use the existing approximate footprint rasterization. Road samples are currently point-stamped at terrain-grid resolution; this is an initial representation, not full triangle rasterization. The heightfield still cannot represent multiple stacked surfaces or overhangs.
- No compile, Godot runtime, visual, ray-march, or target-GPU validation is claimed yet. The changed terrain lighting appearance remains a visual validation item; no claim is made that the PBR response is fully restored.


## 2026-12-27 — [PR #89: Restore terrain PBR and make SunField occlusion visible](https://github.com/waffle58/city_sim/pull/89)

**What changed**
- Removed the custom terrain `light()` implementation and returned direct/specular lighting to Godot's standard spatial PBR path.
- Applied the SunField visibility term in the terrain fragment stage, retaining the PSSM distance blend and PSSM's normal near-field shadowing.
- Added worker-side shadowed-cell count and maximum shadow-depth diagnostics to the SunField result/status label.
- Included the external caster revision in worker results and stale-result rejection so old road/debug-caster snapshots cannot replace a newer field.

**Why**
The custom light function reconstructed only a simplified portion of Godot's lighting response and was not a suitable foundation for preserving the terrain's original appearance. The broad terrain field is now applied without replacing the engine's normal lighting path. Diagnostics report whether the uploaded field actually contains occlusion rather than treating a successful texture upload as proof of working shadows.

**Validation status**
- Source changes prepared; Cargo/Godot runtime and target-GPU visual validation remain required. No runtime success or performance improvement is claimed.


## 2026-12-27 — [PR #90: SunField quality, footprint accuracy, and boundary reconstruction](https://github.com/waffle58/city_sim/pull/90)

**Status: merged.**

- Target the SunField operating range of roughly 100 m to 500 m–1 km, before terrain imposters take over.
- Decouple SunField sampling resolution from terrain mesh resolution and compare 1 m and 0.5 m grids under explicit memory and upload budgets.
- Correct box/building caster rasterization so sub-cell footprints are represented without systematic expansion from coarse floor/ceil stamping.
- Validate the directional sweep independently from rasterization and shader sampling, including diagonal and shallow-sun cases.
- Prototype optional boundary reconstruction (geometry-aware smoothing and/or contour/polygon conversion) as a separate stage over the field. It must preserve the underlying shadow footprint rather than hide incorrect caster coverage.
- Compare raw, filtered, and reconstructed outputs on identical deterministic casters; report CPU generation, upload, GPU cost, memory, and visual error separately.
- Keep PSSM for near and complex geometry and retain the existing hybrid transition until field quality is validated. No performance or quality improvement is claimed before runtime and target-hardware measurements.


## Pending — [PR #91: SunField graphics quality overhaul](https://github.com/waffle58/city_sim/pull/91)

**Status: merged.**

- Decouple the SunField sampling grid from terrain mesh resolution. The first implementation uses a 1m grid and samples authoritative terrain heights in world space.
- Rasterize site and debug-box footprints by testing cell centers against their actual bounds rather than blindly expanding floor/ceil index ranges.
- Use linear sub-cell texture reconstruction with a narrow visibility threshold, prioritizing sharp boundaries over broad filtering.
- Continue with independent geometric sweep validation, contour/polygon reconstruction experiments, complete material/transition integration, and deterministic distance-based calibration.
- Validate the complete renderer at 100m, 250m, 500m, and 1km; measure CPU generation, texture upload, GPU cost, memory, and frame-time percentiles. No runtime or performance result is claimed yet.


## 2026-12-27 — [PR #92: SunField contour reconstruction and leakage correction](https://github.com/waffle58/city_sim/pull/92)

**Status: merged.**

- Established the follow-up scope for contour reconstruction and leakage correction.
- Implementation continues in PR #93.

## 2026-12-27 — [PR #93: SunField vector boundary implementation](https://github.com/waffle58/city_sim/pull/93)

**Status: merged.**

- Add marching-squares contour extraction over the derived shadow-depth field, with interpolated world-space edge crossings.
- Resolve ambiguous saddle cells deterministically using the bilinear cell-center value.
- Keep contour extraction separate from source ceiling data; no raster occlusion values are modified or dilated.
- Add tests for sub-cell interpolation, world origin/cell-size mapping, source-field immutability, invalid thresholds, and saddle-cell segment counts.
- Continue with segment stitching, closed-region validation, triangulation, and Godot presentation.
- Trace and correct leakage across caster footprint rasterization, directional sweep interpolation, texture filtering, and receiver-height thresholding.


## 2026-12-27 — [PR #94: SunField vector rendering and organic caster support](https://github.com/waffle58/city_sim/pull/94)

**Status: merged.**

- Pass interpolated marching-squares contour segments from the Rust worker to Godot.
- Stitch closed contour loops and triangulate them into an optional vector shadow overlay, with a graphics-panel A/B toggle against raster shading.
- Add ellipsoid debug casters whose actual upper-surface heights and elliptical footprints are rasterized into the SunField input; do not approximate them as rectangular boxes.
- Add round and elongated organic casters to the deterministic shadow benchmark.
- Continue leakage validation and correct the underlying footprint/sweep/receiver issue rather than masking it with blur or shadow shrinkage.
- Validate loop topology, open field-boundary behavior, organic silhouettes, and Godot runtime before treating vector mode as production-ready.


## 2026-12-27 — [PR #95: Make SunField vector contours visible](https://github.com/waffle58/city_sim/pull/95)

**Status: merged.**

- Keep raster SunField shading active in vector mode; render vectors as an overlay rather than replacing the reliable raster path.
- Replace closed-loop-only polygon reconstruction with independent segment ribbons so open contours, field-boundary contours, and disconnected segments remain visible.
- Expose contour segment and generated triangle counts in the SunField status.
- Preserve the raster's linear reconstruction independently of raw contour extraction; align contour threshold to the raster transition.
- Validate that contour geometry appears for deterministic box and ellipsoid casters and remains aligned to terrain.
- Post-merge compiler fix: copy the rebuilt ceiling buffer into owned storage before extracting contours, ending the mutable borrow from `SunField::rebuild`.


## Pending — [PR #96: Filled SunField shadow polygons](https://github.com/waffle58/city_sim/pull/96)

**Status: superseded by PR #104.**

- Replace the thick independent contour ribbons with filled, ground-conforming shadow triangles generated directly from the raw shadow-depth field.
- Clip four center-fan triangles per partially covered cell against a consistent 0.045m depth threshold; fully shadowed cells use two triangles. This avoids global contour stitching, loop closure, holes, and field-edge topology failures.
- Preserve the raster shader as the reference/fallback and display filled polygons as an optional overlay.
- Remove obsolete contour-ribbon payload transfer. Add Rust tests for empty and bounded non-empty polygon output.
- Keep anti-bleed correction separate; no claim that polygon rendering fixes raster leakage.
- Update version to `0.03-25-96-PreAlpha`.


## Pending — [PR #97: SunField vector geometry correctness](https://github.com/waffle58/city_sim/pull/97)

**Status: superseded by PR #104.**

- Establish the Rust-to-Godot polygon payload as world-space XYZ triangles and explicitly transform vertices into the MeshInstance3D local coordinate system.
- Reject non-finite and zero-area triangles at the rendering boundary and report invalid/degenerate counts plus generated world-space Y bounds.
- Preserve raster/PSSM behavior while isolating vector geometry. Raster bleed is not claimed fixed.
- Next gates: mathematically verify winding and terrain conformity, add deterministic geometric tests, then diagnose raster texel/receiver alignment against Godot 4.7.2 documentation and measured scene transforms.
- No guessed mesh lift or dilation introduced; no runtime validation claimed.
- Version: `0.03-26-97-PreAlpha`.


## [PR #98: SunField projection and receiver correctness](https://github.com/waffle58/city_sim/pull/98)

**Status: merged.**

- Confirmed mismatch: rendered terrain cells use triangles `[a,b,c]` and `[b,d,c]`, while `Terrain::height_at()` uses bilinear interpolation. Added `height_at_mesh_surface()` to reproduce the actual base-LOD triangle surface and use it for SunField receiver/caster snapshots.
- Added tests distinguishing rendered triangle interpolation from bilinear interpolation, plus analytic directional shadow-displacement tests for all eight horizontal octants. No sweep-sign change was made because derivation showed the current major/minor traversal sign convention is consistent.
- Replaced center-fan polygon clipping with two-triangle cell clipping and an asymptotic-decider diagonal for saddle cases. This removes the invented center sample and gives deterministic connectivity. Further coverage/topology validation remains required.
- Made raster and vector SunField modes mutually exclusive. Added a vector material shader that uses the same PSSM fade interval as the terrain shader, so the polygon overlay fades in with the raster path's existing transition policy.
- Raster bleed remains under investigation; no arbitrary threshold widening, offset, or dilation added.
- PSSM/Godot standard surface lighting remains responsible for near-field and caster self-shadowing; SunField remains broad terrain occlusion.
- Version: `0.03-27-98-PreAlpha`.


## [PR #99: Terrain mesh sampling test correction](https://github.com/waffle58/city_sim/pull/99)

**Status: merged.**

- Corrected mesh-surface interpolation tests to query coordinates relative to `Terrain::flat()`'s centered world origin. Previous test coordinates were outside the one-cell terrain and were clamped to its edge.
- Corrected the second test's expected value for the rendered second triangle from 11.25 to 10.0 world height units.
- No production interpolation code changed. Version: `0.03-28-99-PreAlpha`.


## Pending — [PR #100: SunField vector depth-overlap correction](https://github.com/waffle58/city_sim/pull/100)

**Status: superseded by PR #104.**

- Confirmed the vector overlay is an alpha-blended transparent spatial shader while its triangles are coplanar with the opaque terrain. Godot 4.7 Forward+ rejects fragments at exactly equal depth; this can create missing patches even when polygon geometry is valid.
- Added a reverse-Z depth tie-break that advances the fragment depth by exactly one representable 32-bit float step toward the camera. World-space vertices remain unchanged, and the normal depth test remains enabled so foreground casters still occlude the overlay.
- Left polygon extraction, scalar thresholds, smoothing, and raster SunField unchanged to isolate this rendering correction.
- Godot references: spatial shader depth-test behaviour and reverse-Z depth convention. Runtime validation remains required.
- Version: `0.03-29-100-PreAlpha`.


## Pending — [PR #101: Terrain triangle test expected-height correction](https://github.com/waffle58/city_sim/pull/101)

**Status: draft / awaiting validation.**

- Corrected the second-half mesh triangle test's expected height from 10.0 to 11.25.
- For the [b,d,c] triangle at local coordinates (tx=0.75, tz=0.75), barycentric weights are 0.25, 0.50, and 0.25. With vertex heights 5, 15, and 10, the rendered surface height is 11.25.
- No production terrain sampling code changed. Version: `0.03-30-101-PreAlpha`.


## Pending — [PR #102: SunField vector receiver-triangle alignment](https://github.com/waffle58/city_sim/pull/102)

**Status: superseded by PR #104.**

- Confirmed the rendered terrain mesh uses the fixed cell split `[a,b,c]` and `[b,d,c]`.
- SunField polygon extraction was instead using the opposite diagonal by default and could switch diagonals again in saddle cells using a bilinear asymptotic decider. This makes vector receiver geometry inconsistent with the actual terrain surface and can create mismatched interpolation/coverage.
- Vector polygons now use the exact terrain mesh split for every cell. Updated saddle tests to enforce fixed receiver topology.
- Raster shader, depth bias, thresholds, and smoothing are unchanged. Version: `0.03-31-102-PreAlpha`.


## Pending — [PR #103: Fixed-triangle polygon coverage test correction](https://github.com/waffle58/city_sim/pull/103)

**Status: superseded by PR #104.**

- Updated the single-corner polygon coverage reference to match the terrain's fixed receiver diagonal.
- Only one of the two source triangles contains the nonzero top-left corner, so clipping produces one triangle, not two.
- At threshold 1 for a corner value of 2, the clipped triangle area is 0.125 world-cell², not 0.25. No production geometry code changed.
- Version: `0.03-32-103-PreAlpha`.


## Pending — [PR #104: Retire SunField vectorization and isolate raster bleed](https://github.com/waffle58/city_sim/pull/104)

**Status: draft / implementation in progress.**

- Remove the experimental contour and filled-polygon extraction paths from the Rust SunField, bridge payload, Godot terrain renderer, vector shader, and graphics-panel toggle.
- Keep the raster SunField texture as the sole broad-shadow presentation path; preserve the existing sweep, caster inputs, PSSM configuration, terrain PBR lighting, and raster filtering while isolating this cleanup.
- Replace the raster payload's absolute ceiling heights with per-sample nonnegative shadow depth (`max(ceiling - sampled_ground_height, 0)`). This prevents texture interpolation of absolute heights from being compared against a differently interpolated terrain surface.
- Add Rust regression tests for zero depth on uneven unshadowed terrain and exact per-sample ceiling-minus-ground conversion. Keep linear filtering and the existing threshold unchanged so any remaining edge bleed can be isolated separately.
- Continue checking world-to-grid and texel-center mapping; this first correction does not claim to eliminate filtering-related edge spread.
- Validate Rust tests/build, GDExtension build, Godot 4.7.2 parse/scene load, and deterministic flat-ground/sloped-ground caster cases. Runtime visual validation remains pending until performed.
- Version: `0.03-33-104-PreAlpha`.


## [PR #105: PSSM-only runtime and SunField legacy retirement](https://github.com/waffle58/city_sim/pull/105)

**Status: merged on 2026-12-28.**

- Make Godot's standard terrain PBR material and the existing tuned two-split PSSM the only active terrain shadow path.
- Remove SunField generation/polling, texture creation/upload, terrain shader assignment, status UI, and runtime toggle from the normal game loop.
- Keep the Rust SunField algorithm, bridge worker implementation/request API, and SunField shader source in the repository as legacy code. Do not start the worker thread during normal CityBridge initialization; legacy endpoints fail closed until explicitly reactivated.
- Preserve the PSSM baseline: two splits, 140m maximum distance, 12% first split, and 80% fade start. Preserve sky ambient, terrain material color, SSAO, tone mapping, and the PSSM checkbox.
- Keep subsequent graphics work minimal. The next implementation priority is terrain and road interchanges, which have been deferred too long. Graphics changes should be limited to concrete blockers for those systems; no broad material/texture overhaul or new renderer work. Keep SunField legacy unless PSSM's range or cost becomes a demonstrated limitation.
- Version: `0.03-34-105-PreAlpha`.
- Validation required: Cargo workspace tests/build, GDExtension build, Godot 4.7.2 parse/scene load, and runtime confirmation that terrain receives standard PBR plus native PSSM with no SunField requests or uploads.


## [PR #106: Safe road-material compatibility and graphics closeout](https://github.com/waffle58/city_sim/pull/106)

**Status: merged on 2026-12-28.**

- Keep the existing asphalt, concrete, marking, and sidewalk material resources unchanged; no shader, texture, UV, normal, or color changes are included.
- Preserve the existing guarded tangent-generation path: tangents are generated only when normals and UVs match the vertex count; otherwise the renderer warns and uses the original arrays.
- Remove the obsolete road-to-SunField caster submission from the road rebuild path. It is not part of active PSSM rendering and must not be called while SunField is legacy.
- Align the scene's serialized DirectionalLight3D shadow distance with the existing UI/runtime PSSM baseline at 140m (two splits, 12% first split, 80% fade start).
- No material assets or road geometry are altered. Version: `0.03-35-106-PreAlpha`.
- Validation: inspect material resource references; run Godot 4.7.2 parse/scene load and road rebuild; visually compare asphalt/concrete/markings/sidewalks before and after; confirm PSSM remains enabled and no SunField road submission occurs.


## [PR #107: Editor road-node shadow cleanup](https://github.com/waffle58/city_sim/pull/107)

**Status: merged on 2026-12-28. Runtime validation was not performed.**

- Disabled shadow casting on the road-node marker MultiMesh only.
- Preserved marker appearance, placement, visibility rules, and editor/debug behavior.
- No road geometry, terrain, material, shader, UV, normal, tangent, or PSSM changes.
- Version: `0.04-1-107-PreAlpha`.

## [PR #108: Road intersection audit and geometry contracts](https://github.com/waffle58/city_sim/pull/108)

**Status: merged on 2026-12-28.**

- Audited the live Rust/Godot road and terrain source rather than relying on the supplied December 22 code snapshot.
- Confirmed stable road/node/profile IDs, adjacency rebuilding, baked straight/Bézier geometry, atomic plan-view auto-intersection staging, and current junction patch generation.
- Identified the main junction limitation: the Rust outline is a convex hull of approach carriageway edges, while the bridge fills it with a triangle fan at the average endpoint height of all connected approaches.
- Confirmed that crossing detection is 2D and currently creates graph connectivity for plan-view crossings without an elevation-separation test.
- Confirmed terrain already has chunked rendering data, chunk revisions, LOD index sets, exact mesh-surface raycasting, and a Godot PBR renderer. Terrain source generation is flat-only; terrain is not included in save/load; road terrain requests currently return an empty list.
- Reordered 0.04 so at-grade intersection geometry and road elevation/topology precede full terrain sources/editing/persistence.
- Version: `0.04-2-108-PreAlpha`.

## Pending — PR #109: Continuous at-grade junction geometry

**Status: draft implementation on `pr-109-continuous-junction-geometry`; validation pending.**

- Added a Rust-owned `JunctionTriangle` representation with a per-triangle surface identifier string, keeping junction geometry independent of a fixed asphalt/concrete enum.
- Replaced the bridge's single dominant-material, averaged-height patch with per-triangle material routing and per-vertex elevations.
- Kept the legacy convex-hull outline as the footprint for this first migration to reduce regression risk; the existing `junction_outline` API remains intact while a replacement footprint is developed and tested.
- Assigned triangles to approach sectors and boundary vertex heights to the nearest approach carriageway edge. This is an initial graded patch, not yet a general solution for arbitrary grade differences or complex profile transitions.
- Added deterministic four-material/graded-approach tests and variable 3-, 4-, 5-, 6-, and 8-arm stress cases with skewed approach directions, unequal lengths, and asymmetric lane distributions.
- Current renderer still has only asphalt and concrete batches. Unknown surface IDs remain distinct in the simulation geometry but temporarily render through the asphalt batch until matching Godot materials are registered.
- Preserved road strips, sidewalks, curb meshes, markings, PSSM, and serialized save data. Numeric save-format version remains unchanged; human-readable version is `0.04-3-109-PreAlpha`.
- Required before merge: Cargo workspace tests/build, GDExtension build, Godot 4.7.2 parse/scene load, and visual inspection of the intersection stress layout. Do not treat the new geometry as production-ready until these checks pass.


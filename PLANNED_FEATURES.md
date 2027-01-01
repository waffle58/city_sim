## Sidewalk slab joints and curb continuity (PR #126)

- [ ] Validate constant 1.5 m sidewalk joint spacing on straight roads, shallow bends, Bézier curves, and intersection returns.
- [ ] Confirm transverse joints follow the local sidewalk cross-section through curved returns.
- [ ] Confirm the curb/sidewalk longitudinal joint remains continuous through road connections and intersections.
- [ ] Inspect curb width at tight apexes and ensure miter limiting does not cause pinching.
- [ ] Replace placeholder joint geometry with normal-map detail when supported by the sidewalk material.
- [ ] Continue follow-up work on solid/double marking continuity where independently generated segment endpoints remain visible.

# Planned Features — PR execution roadmap

This is the authoritative forward plan. Historical release notes remain archived below; the active 0.04 sequence takes precedence where older notes conflict.

## Current PR work

### PR 125 (in progress): `0.04-23-125-RoadMarkingAndSurfaceTiling-PreAlpha` — Road marking phase and junction surface tiling
- Keep dash phase continuous across compatible degree-two road connections, while stopping phase propagation at branches and profile changes.
- Preserve solid, double, dashed, and none marking styles for center and lane markings.
- Tile junction sidewalk and curb textures at physical-distance scale; avoid endpoint interpolation that stretches texture over long returns.
- Increase junction curve sampling and curb tessellation for smoother close-range geometry.

### PR 124 (merged): `0.04-22-124-RoadJoinTextureFixes-PreAlpha` — Shallow road joins and junction texture continuity
- Generate a shared two-arm bend patch for shallow but visible directional changes while keeping exact/nearly exact collinear joins as ordinary continuous roads. Validate below, at, and above the 0.25-degree cutoff, including asymmetric profiles, curved approaches, mild grades, and short segments.
- Keep asphalt, curb, and sidewalk boundaries owned by the same sampled connection geometry. Confirm no triangular wedges, overlaps, z-fighting, or sidewalk/curb discontinuities.
- Preserve road edge and lane markings through shallow two-arm bends without applying branch-intersection marking rules. Verify dashed phase behavior at both ends of the bend.
- Use curve-following metric UVs for junction sidewalks and rounded curb faces, with stable across-surface orientation and consistent tiling at approach mouths. Preserve curb profile subdivisions and shape.
- Keep dashed phase anchored to segment origin and omit any dashed interval clipped by junction trimming. Validate trim intersections at dash starts, dash ends, and dash middles; verify solid/double markings are unchanged.
- Run focused regression tests, `cargo test --workspace`, bridge/GDExtension build, Godot 4.7.2 parse/runtime, and visual checks before merge.

## Release numbering and bookkeeping

- Release identifier format: `VERSION-RELEASE_PR-GITHUB_PR-PreAlpha`.
- The release-PR counter resets for a new game version; GitHub PR numbers never reset.
- Version 0.03 graphics closeout ended at `0.03-35-106-PreAlpha`. Version 0.04 began with PR #107.
- PRs #107–#112 are merged, ending at `0.04-6-112-PreAlpha`. PR #113 established the grade-propagation baseline (`0.04-7-113-PreAlpha`); PR #114 added the shared junction solver (`0.04-8-114-PreAlpha`); PR #115 preserved approach-mouth boundary vertices (`0.04-9-115-PreAlpha`). PR #116 addresses junction rendering and intersection-aware debug paths (`0.04-10-116-PreAlpha`).
- Every release PR updates `UPDATES.md`, this roadmap when scope/status changes, and the human-readable version comment immediately below `SAVE_VERSION` in `crates/sim/src/save.rs`. Do not change the numeric save-format version unless the serialized format changes.
- `UPDATES.md` records merged work only after GitHub confirms the merge.

## Active release: 0.04 — intersections before full terrain development

The immediate priority is reliable at-grade road intersections and the geometry around them. Intersections must tolerate modest approach curvature and inclination from the beginning. This does not require a fully editable hilly heightmap system.

Keep horizontal alignment, vertical profile, graph topology, lane/cross-section geometry, junction surface generation, and terrain modification as separate concerns. The current terrain renderer, chunking, and terrain ray-picking already exist; do not schedule a duplicate renderer/picking rewrite. Full non-flat terrain sources, editing, and persistence follow the intersection and interchange foundations.

### Low-priority follow-up — intermittent road chunk visibility

- One first-use auto-intersection briefly left roughly half of an existing road invisible, while its debug lines remained present. Editing the affected section immediately restored its rendered mesh.
- The behavior was not reproducible in subsequent intersection attempts, so treat this as an intermittent renderer/chunk-refresh observation rather than a confirmed geometry defect.
- Revisit if it recurs or during renderer stress testing. Check dirty-chunk invalidation, chunk ownership at junctions, asynchronous result ordering, and mesh replacement/retirement; verify that edits and intersections cannot leave a valid road segment without its visible mesh.

### PR 1 (107): `0.04-1-107-PreAlpha` — Editor road-node shadow cleanup
**Status: merged on 2026-12-28; runtime validation not performed.**

- Disable shadow casting on the road-node marker MultiMesh only.
- Preserve marker appearance, placement, visibility, and editor/debug behavior.
- No road geometry, terrain, material, shader, UV, normal, tangent, or PSSM changes.

### PR 2 (108): `0.04-2-108-PreAlpha` — Road intersection audit and geometry contracts
**Status: merged on 2026-12-28.**

- Record the live-source road graph, curve, elevation, auto-intersection, junction-surface, terrain, bridge, renderer, and save/load behavior.
- Preserve the existing stable-ID graph, baked curve representation, atomic auto-intersection staging, and current road materials.
- Establish explicit contracts for connected at-grade junctions versus plan-view crossings, approach boundary ownership, junction surface height continuity, deterministic geometry, and modest slopes/curves.
- Add no speculative renderer or terrain rewrite. Identify missing regression tests before implementation begins.

### PR 3 (109): `0.04-3-109-PreAlpha` — Continuous at-grade junction geometry
**Status: merged; runtime validation and visual review remain pending.**

- Add a material-aware junction triangle representation. Every triangle carries a surface identifier string; junction topology is not limited to the renderer's current asphalt/concrete catalogue.
- Replace the bridge's single dominant-material, averaged-height fan with per-triangle surface ownership and per-vertex elevation.
- Retain the existing convex-hull footprint during this first migration.
- Assign triangles to approach sectors and derive boundary elevations from the nearest approach carriageway edge. This is an initial graded surface, not a claim that arbitrary grade blending is solved.
- Unknown materials retain their identity in Rust and temporarily render through the asphalt batch.

### PR 4 (110): `0.04-4-110-PreAlpha` — Junction generation correctness corrections
**Status: merged; tests authored but not run.**

- Restrict full junction generation to nodes with at least three connected approaches.
- Require connected approaches to agree on their shared endpoint elevation within 0.05 m; reject incompatible junction generation rather than averaging conflicting heights.
- Cover two-arm bend exclusion and inconsistent fixed endpoint elevations. The convex-hull footprint and road-strip overlap remain limitations.

### PR 5 (111): `0.04-5-111-PreAlpha` — Road segment termination at junction boundaries
**Status: merged; tests authored but not run, Godot visual validation pending.**

- Find the distance from each connected approach endpoint to the first exit of the junction footprint, including sampled curved centerlines.
- Trim carriageway, shoulders, curbs, sidewalks, sidewalk caps, and markings to the junction boundary.
- Keep ordinary two-arm bends untrimmed. The convex-hull footprint remains; curved sidewalk returns and robust treatment of very short links remain follow-up work.

### PR 6 (112): `0.04-6-112-PreAlpha` — Correct graded junction test fixture
**Status: merged; the fixture now respects the shared-node elevation contract. The first rerun exposed missing grade propagation in the mesh generator.**

- Keep the shared center-node elevation identical across all four test approaches.
- Put grade variation at each approach's far endpoint so the test exercises valid non-flat junction geometry.
- Preserve the runtime 0.05 m shared-node consistency guard; do not weaken production validation.

### PR 7 (113): `0.04-7-113-PreAlpha` — Propagate approach grades into junction surfaces
**Status: current corrective change.** [Stale 2027-01-01: PR #113 merged and recorded as the grade-propagation baseline in the release log, line 35]

- Derive each approach's outward vertical grade from its endpoint elevations and segment length.
- Extrapolate that grade from the shared node to junction boundary vertices using their longitudinal projection along the approach.
- Retain nearest-carriageway-edge ownership for boundary height selection and preserve material-sector assignment.
- Validate graded three-/four-arm meshes, flat approaches, reverse-oriented segments, and deterministic output.

### PR 8 (114): `0.04-8-114-PreAlpha` — Non-flat terrain sources and persistence
**Status: planned; follows the intersection/interchange foundations.**

- Extend the existing flat-only terrain source to deterministic non-flat input, beginning with bounded test terrain and heightmap/procedural source support.
- Preserve the existing Rust-owned height grid, chunk mesh generation, per-chunk revisions, exact terrain raycast, and Godot PBR/PSSM renderer.
- Choose a versioned save representation for terrain source plus edits (or another explicitly justified representation); rebuild derived chunks after load.
- Implement terrain edit operations and road cut/fill requests only after surface ownership and road profile contracts are established.
- Validate interpolation, rendered-triangle sampling, chunk seams, edit/revert behavior, save/load, and road/terrain transitions.

### PR 9 (115): `0.04-9-115-PreAlpha` — Terrain/interchange integration and representative layout
**Status: planned; depends on PRs 3–8.**

- Integrate terrain slopes, cuts/fills, embankments, bridge decks, and underpasses without allowing road meshes to overwrite authoritative terrain samples.
- Build a deterministic test layout containing a mild terrain slope, curved approaches, at-grade intersections, an overpass, ramps, and an underpass.
- Validate road/junction/terrain seams, vertical clearance, graph connectivity, save/load, local rebuild behavior, and failure recovery.
- Profile Rust generation, bridge transfer, Godot mesh rebuild, draw calls, and frame-time percentiles on the same layout.
- Only address graphics issues that demonstrably block geometry inspection or functional validation.

**Road-following movement remains a later milestone.** It should consume the validated graph, junction connectivity, lane geometry, and elevation profiles rather than being mixed into initial intersection generation.



### PR 33 (104): `0.03-33-104-PreAlpha` — Raster-only SunField and bleed correction
**Status: draft / implementation in progress.**

- Remove the experimental vector/contour/polygon pipeline from Rust, the bridge, Godot terrain rendering, and the graphics UI.
- Keep the existing raster SunField path as the only broad-shadow renderer.
- Store nonnegative per-sample shadow depth (`ceiling - sampled_ground_height`) in the raster texture. Do not interpolate absolute ceiling height and subtract a separately interpolated terrain receiver height in the shader.
- Add tests proving unshadowed uneven terrain produces exactly zero depth and shadow depth is computed against the matching sampled receiver.
- Keep linear filtering and the existing 0.015–0.075m threshold unchanged for this correction; measure any remaining filter-edge spread separately.
- Continue auditing world/grid and texel-center alignment. No dilation, broad blur, arbitrary world-space offset, or shadow-footprint shrinkage.
- Preserve the SunField sweep, caster coverage, PSSM configuration, terrain PBR, and existing distance transition unless a verified bleed root cause requires a narrowly scoped change.
- Validate with deterministic flat and sloped receivers, varied caster positions/sizes, sun octants/elevations, Cargo tests/build, GDExtension build, and Godot 4.7.2 parse/runtime.

### PR 20 (91): `0.03-20-91-PreAlpha` — SunField graphics quality overhaul
**Status: scope revised by PR #104; raster-only work continues.**

This PR improves the complete hybrid SunField renderer rather than splitting sampling, caster accuracy, reconstruction, and integration into separate changes. Visual priority is sharp, correctly sized shadows; smoothing must not dilate footprints or hide errors.

**Unified implementation scope**
1. Decouple SunField sampling resolution from terrain mesh resolution; compare 1m and 0.5m grids with explicit memory and upload budgets.
2. Resample authoritative terrain heights into the shadow grid and preserve world-space origin/cell alignment.
3. Correct sub-cell caster coverage for sites, buildings, roads, and debug geometry; avoid systematic expansion from grid rounding.
4. Validate the directional sweep against an independent geometric ray reference over cardinal, diagonal, shallow-sun, and varied-height scenes.
5. Keep raster SunField as the only broad-shadow presentation path. Do not reintroduce contour extraction or polygon overlays in this workstream; any future reconstruction approach requires a separate design and explicit approval.
6. Integrate the raster path into the Godot terrain material with diagnostics, stable PSSM overlap, and correct terrain PBR behavior.
7. Calibrate the complete result at 100m, 250m, 500m, and 1km before terrain imposters take over.
8. Measure worker CPU time, snapshot cost, texture creation/upload, GPU cost, memory, and frame-time percentiles. Capture target RX 580 results when available.

**Completion gate**
- No visible caster-footprint inflation or systematic shadow-size error in deterministic reference scenes.
- Correctly sized raster silhouettes without bleed beyond the native grid/filter reconstruction. Native cell blockiness is accepted for this phase.
- The raster path has correct receiver-relative sampling and bounded edge reconstruction without footprint dilation, broad blur, or vector overlays.
- PSSM remains available; transition distances change only after full-range visual calibration.
- Cargo tests/build, GDExtension build, Godot 4.7.2 parse/runtime, save/load, and target-hardware measurements are recorded honestly.


### PR 12 (81): `0.03-12-81-PreAlpha` — Shadow, graphics, renderer, and editor usability overhaul
**Status: draft / implementation in progress.**

Directional shadow quality is the highest-priority visual objective. This milestone combines controlled lighting/shadow replacement, shared renderer infrastructure, road/terrain migration, and small editor usability corrections.

**Implementation sequence**
1. Build a repeatable shadow calibration rig with a fixed ground plane, multiple caster sizes/heights, labelled near/far placements, and deterministic sun/camera presets.
2. Compare built-in two- and four-split PSSM, cascade distribution/stability, blending/fade, maximum distance, depth/normal bias, pancake behavior, and supported PCF/PCSS filtering. Select the best measured configuration; do not assume a winner.
3. Tune sky-derived ambient contribution and direct sunlight using neutral PBR calibration materials. Retain Godot Forward+ and native PBR.
4. Validate ORM/AO channel packing, texture import settings, normal maps, UV/tangent contracts, and SSAO contribution. Benchmark stochastic versus conventional road texture sampling.
5. Define shared spatial render-region identity, bounds, boundary ownership, and cross-region dependencies.
6. Define renderer-independent owned geometry payloads, identity, revisions, counts, and memory estimates.
7. Implement safe build/validate/stage/upload/replace/retire lifecycle. Failed, invalid, or stale results must preserve the previous valid representation.
8. Add dirty-region invalidation, dependency expansion, bounded queues, and explicit CPU-preparation/main-thread Godot upload boundaries.
9. Migrate roads and terrain onto shared region lifecycle, ownership, residency hooks, and instrumentation while retaining specialized geometry generators.
10. Replace network-wide road rebuilds with spatially bounded updates; preserve terrain chunk revisions, LOD index buffers, and local dirty behavior.
11. Extend diagnostics for regions, resident meshes, geometry counts, rebuild causes, preparation/upload timings, queue depth, stale results, and memory estimates.
12. Improve editor usability: horizontal Save/Sprinkle toolbar controls, ghost-cube adder in a Debug tab, and a movable Editor Tools window that fits the viewport and collapses when selection is empty.
13. Validate shadow quality/performance, renderer failure/stale/local-invalidation behavior, road/terrain output, editor interactions, save/load, Cargo tests, GDExtension build, and Godot 4.7.2 loading.

**Architecture and scope constraints**
- Rust remains authoritative for simulation/world data and deterministic geometry inputs; Godot owns scene resources, materials, visibility, and GPU presentation.
- Roads and terrain share infrastructure, not a forced generic geometry generator.
- Godot object/resource mutation and GPU upload remain on the main thread unless a specific API is proven safe.
- Keep VSM, custom SDSM, custom RenderingDevice rendering, hardware ray tracing, and expensive real-time GI out of the baseline unless evidence justifies separate review.
- Advanced atmosphere, volumetric clouds, and content/texture production remain separate work.

**Completion gate**
- Shadow replacement is selected through controlled comparisons, implemented, visually reviewed, and benchmarked.
- Shared region lifecycle and road/terrain migration are exercised with local invalidation, stale-result rejection, failure retention, and safe retirement.
- Existing road/terrain material, UV, normal/tangent, LOD, and save/load contracts remain intact.
- Editor toolbar and movable-window changes are verified at standard and constrained viewport sizes.
- No claimed performance win without repeatable measurements.

## Completed release: 0.02 — road/editor stabilization

### PR 4 (58): `0.02-4-58-PreAlpha` — Road profile editor workflow and safe profile editing
**Status: merged in PR #58.**

- Put road-profile creation/editing behind a collapsible section available only in Road tools. Keep the content in a bounded vertical `ScrollContainer` so it cannot push the rest of the editor beyond the viewport or block road placement when collapsed.
- Preserve a compact always-visible profile selector and road-placement controls; expanding the profile editor must be an intentional action.
- When saving profile edits, ask whether to update the existing profile (all roads referencing its stable ID change) or create a duplicate (existing roads retain their current profile). Make the impact explicit before applying.
- Preserve profile IDs and segment references through duplicate, update, delete, save/load, and assignment. Add regression tests for both save choices, selected-road assignment, and legacy saves.
- Ensure all text entry owns keyboard input, including the internal `LineEdit` inside each `SpinBox`. Global mode shortcuts and camera WASD must not fire while a text editor is active. Prefer GUI-first/unhandled keyboard processing for global shortcuts, with a focus-owner guard as a second line of defense.
- Keep the panel usable at the default viewport and smaller window sizes; test long profile lists, scroll focus, collapsed state, and road creation after closing the editor.
- Keep the current UI as a functional prototype. This PR is a focused workflow/safety fix, not the editor architecture or visual redesign. The UI work is now split: foundational editor architecture (UI A) is moved forward into 0.03, while the visual redesign (UI B) remains in 0.05. Neither part changes this PR's focused workflow/safety scope.

**Current-source audit for PR 4**
- `editor_ui.gd` already wraps the entire context panel in one vertical `ScrollContainer`; the profile form itself is not collapsible and currently shares that scroll area with road-placement controls. PR 4 should preserve the existing outer scroll behavior, add a dedicated collapsed profile section inside the Road context, and verify nested scrolling does not steal wheel input from the viewport/camera.
- The profile form currently exposes a text field for the surface key. Material selection is deliberately assigned to PR 6, not PR 4.
- A separate **Duplicate** button existed, but **Save profile** immediately called `update_road_profile()` on the selected stable ID. PR #58 replaces the ambiguous two-button workflow with one save dialog: Update Existing explicitly updates all roads sharing the stable ID; Create Duplicate creates a new profile without reassigning existing roads.
- The Rust profile layer already has stable IDs, validation, update/create/delete methods, prevents deleting profiles still referenced by segments, and has tests for stable IDs/shared updates. PR 4 should extend those tests for the UI choice and segment assignment rather than rebuilding the profile data model.
- `editor_modes.gd` currently handles shortcuts in `_input()`. PR 4 should move global key shortcuts to a GUI-after-input callback such as `_unhandled_key_input()` (or a deliberate shortcut callback), and retain explicit focus protection for camera movement. The existing `LineEdit` / `TextEdit` focus check does not currently make the event GUI-first because it runs in `_input()`.

**Research findings for PR 4**
- Godot 4.7 documents that `SpinBox` uses an underlying `LineEdit` and exposes it through `get_line_edit()`. Focus handling must therefore account for that inner control, not only the outer `SpinBox`. See [SpinBox documentation](https://docs.godotengine.org/en/4.7/classes/class_spinbox.html).
- Godot's `_unhandled_key_input()` runs only after GUI controls have had the opportunity to consume a key event; the Node documentation specifically recommends it for gameplay keyboard handling. This is a better default for global editor hotkeys than intercepting every key in `_input()`. Retain an explicit focus-owner check for camera polling and edge cases. See [Node input callbacks](https://docs.godotengine.org/en/stable/classes/class_node.html).
- A `ScrollContainer` provides automatic scrollbars when its child exceeds the viewport and accepts one child control; a `VBoxContainer` is the usual content child. Use a bounded container and test focus-follow behavior rather than nesting several competing scroll areas. See [ScrollContainer](https://docs.godotengine.org/en/4.8/classes/class_scrollcontainer.html) and [Godot containers](https://docs.godotengine.org/en/latest/tutorials/ui/gui_containers.html).
- For material discovery, Godot 4.7's `ResourceLoader.list_directory()` can enumerate project resources, but directory ordering is not deterministic. `DirAccess` has export caveats for `res://`, while `ResourceLoader` accounts for imported resource remapping. The implementation should enumerate a deliberate material registry/catalog (stable IDs plus resource paths), sort it deterministically, and use ResourceLoader to load the registered resources. Do not make arbitrary filesystem scans the source of truth for material identity. See [ResourceLoader](https://docs.godotengine.org/en/4.7/classes/class_resourceloader.html), [DirAccess](https://docs.godotengine.org/en/4.7/classes/class_diraccess.html), and [asset import process](https://docs.godotengine.org/en/4.7/tutorials/assets_pipeline/import_process.html).
- Research recommendation: keep profile data authoritative in Rust/save-owned records, keep the Godot UI as an editor for those records, and make the duplicate-vs-update choice explicit at the commit boundary. Do not let UI widget state become a second profile database.

**PR 4 validation gate**
- Godot 4.7.2 parses all touched scripts without warnings-as-errors.
- Typing letters, WASD, Alt+R, V, B, and Escape in every text field does not activate editor/camera shortcuts; focus release restores them.
- SpinBox typing, arrow buttons, mouse-wheel changes, and Enter submission all work.
- The profile panel collapses/expands, scrolls at multiple viewport sizes, and cannot block road placement while collapsed.
- Updating a profile changes every intended referencing road; duplicating changes only the new/assigned roads. Save/reload preserves IDs and assignments.

**System-selection research — PRs 4–7 and the terrain milestone**

These are implementation decisions to validate against the project, not dependencies already adopted. Do not add a library or redesign a subsystem merely because it appears in this research.

#### PR 4 (58): profile editor and input ownership
- Keep the current Rust RoadProfile/Roads layer authoritative. It already owns stable profile IDs and exposes create, update, delete, assignment, validation, and in-use deletion protection. Godot should edit a draft/snapshot and call one explicit commit operation; it must not become a second profile database.
- Keep the existing outer context_scroll as the single scroll owner for the Road context panel. Add a collapsed profile-editor foldout within it. Avoid a nested ScrollContainer unless runtime testing proves the existing one cannot contain the profile form; nested wheel handling can compete with camera/viewport input. Use a Button/VBoxContainer visibility toggle rather than depending on a newer convenience control.
- On Save, show two explicit commit paths. Update existing calls the Rust update API with the existing stable ID and intentionally affects every segment referencing it. Create duplicate calls the create API, selects the new profile ID, and leaves existing segments assigned to the original. If a particular road should receive the duplicate, assign that segment through the existing segment-profile API; do not silently rewrite all assignments.
- Move global mode shortcuts from editor_modes.gd's current _input() path to _unhandled_key_input() (or a deliberately registered shortcut path) so GUI controls can consume keys first. Keep a focus-owner guard for camera polling. Include SpinBox.get_line_edit() in focus tests because the numeric control delegates text entry to an internal LineEdit.
- Do not add a new profile storage abstraction, database, or custom Resource type for this patch. A small draft/commit boundary plus the existing Rust APIs is enough.

### PR 7 (61): cross-section geometry
- Keep the road cross-section and its dimensions authoritative in Rust. Build curb, sidewalk, shoulder, and cap geometry from one ordered cross-section description; avoid separate scripts each inventing lateral offsets. Sidewalk joints are currently omitted and will be designed as a separate future feature.
- Generate the visible curb as a swept bevel/profile along the baked centerline. Use the local tangent/side frame already used by road strips; calculate consistent normals and UV distance from the same samples. Handle tight bends with bounded miters/bevel joins rather than allowing spikes or self-intersection.
- Keep the untextured sidewalk end-cap as a separate geometry surface with its own purpose and material choice (no texture). Do not conflate it with the visible curb or treat it as the permanent road-to-terrain transition.
- Do not emit sidewalk expansion-joint geometry in the current renderer. When joints return, design them as a separate feature with a dedicated texture or authored geometry that follows the complete sidewalk boundary.
- Preserve the current architecture: Rust/bridge emits packed vertex, normal, UV, and index arrays; Godot uploads those arrays as ArrayMesh surfaces. Godot's ArrayMesh API supports indexed surfaces and separate per-surface materials; its documented winding is clockwise. Validate winding, normals, index bounds, UV scale, and surface separation. See https://docs.godotengine.org/en/4.7/classes/class_arraymesh.html and https://docs.godotengine.org/en/4.7/tutorials/3d/procedural_geometry/arraymesh.html.
- Add focused Rust tests for signed cross-section ordering, zero-width sidewalks, asymmetric shoulders/sidewalks, and one-way profiles. Keep emitted surfaces finite and all indices in bounds.
- The curb transition must span the configured curb width as a continuous ramp; do not use a tiny chamfer that leaves a predominantly vertical rise. At the default 0.15 m width and 0.15 m height, the intended transition is approximately 45 degrees.
- Keep sidewalk tops in a dedicated mesh surface batch but share the concrete ShaderMaterial and source maps with curb/shoulder concrete. Use road-aligned metric UVs for directional brushed textures; current concrete tile scale is 2 m × 2 m. Sidewalk brush strokes run across sidewalk width, while curb/shoulder strokes follow the road. Keep vertical end caps untextured.
- Do not introduce a physics-based curb or per-road MeshInstance3D hierarchy for this geometry. Keep the existing batched mesh path unless profiling demonstrates a need to change it.

#### PR 8 (62): material catalog and surface selection
- Introduce a small explicit Godot-side material catalog/registry: stable string ID, display name/category, resource path, supported surface role(s), and loaded shared Material resource. Sort display entries by stable ID/name. Road profiles store IDs; the renderer resolves IDs to shared resources.
- Do not use directory enumeration order as identity. Godot 4.7 ResourceLoader.list_directory() explicitly returns a non-deterministic order; use it only as an optional discovery aid, then validate against a curated manifest/registry and sort. Use ResourceLoader.load() for imported project assets so exported paths resolve correctly. See https://docs.godotengine.org/en/4.7/classes/class_resourceloader.html and https://docs.godotengine.org/en/4.7/tutorials/assets_pipeline/import_process.html.
- Split the current single road-profile surface key into independent road-surface and sidewalk-surface IDs, with a migration/default for existing saves. Keep curb and median IDs reserved until those material slots are actually implemented.
- Resolve missing/unknown IDs to an explicit default and report the fallback once; never silently select an arbitrary first resource. Keep resources shared and avoid duplicating a material per segment.
- Diagnose the sidewalk and paint using source albedo, import color space, packed channels, normal strength, roughness, and lighting. Albedo uses the sRGB path; normal/roughness/metal/AO data are linear. Tune source/import/material causes before compensating with arbitrary tint.
- Add a tiny material-catalog test fixture with intentionally unsorted entries, a missing ID, and duplicate IDs. Verify deterministic dropdown order and stable resolution in an exported build, not just the editor.

#### PR 9 (63): intersection geometry and topology
- Keep topology generation separate from triangulation and rendering. First derive a deterministic junction boundary from connected road approaches, lane directions, and cross-section extents; validate that boundary before asking a tessellator to fill it.
- Prefer producing simple, non-self-intersecting outer contours (and explicit holes only if the geometry truly requires them). Do not rely on a triangulator to repair incorrect road topology.
- Research candidates, but do not select a crate without a small corpus prototype: earcut is a focused polygon-with-holes triangulator with reusable buffers; lyon_tessellation handles complex path fill/stroke tessellation; newer self-intersection-capable crates may be worth benchmarking but need maturity/API/license review. References: https://docs.rs/earcut/latest/earcut/, https://docs.rs/lyon_tessellation/latest/lyon_tessellation/struct.FillTessellator.html, https://docs.rs/triangulator/latest/triangulator/.
- Build a geometry corpus covering acute/tangent approaches, T/cross/multi-arm junctions, unequal widths, one-way/asymmetric approaches, overlapping roads, nearby intersections, and degenerate/near-zero angles. Assert polygon validity, area coverage, no inverted/zero-area triangles, no holes filled accidentally, and deterministic output.
- Prototype candidate triangulators against that corpus and benchmark only after correctness. Keep the selected implementation behind one internal junction-tessellation interface so it can be replaced without changing road topology.

#

#### PR 8 (77): `0.03-8-77-PreAlpha` — In-game performance HUD and measurement foundation
**Status: merged in PR #77; GDScript parse correction tracked in PR #78.**

Goal: replace the noisy legacy profiler presentation with a compact, always-available in-game performance HUD that reports the measurements needed to make rendering decisions. This is instrumentation and presentation infrastructure, not a visual-polish pass.

**HUD metrics**
- Display current FPS and frame time (milliseconds) as the primary, immediately readable values.
- Display simulation/process tick time and physics tick time separately where the engine exposes meaningful measurements. Label exactly what each value measures; do not imply that a callback duration is the entire simulation tick if it is only one measured scope.
- Show frame-time consistency through a compact frame-time history/graph or percentile/variance indicator that is cheap to maintain. Do not add a complicated or expensive consistency calculation; a small rolling sample/range or p95/p99 updated at a low frequency is sufficient. Keep the graph optional/collapsible if it competes with the world view.
- Display CPU usage, GPU usage, and memory usage with two clearly distinguished values for each: total system usage and this process's usage.
- Fetch system and process metrics from appropriate OS/engine APIs where supported. Never fabricate a GPU percentage if the platform/driver does not expose a reliable value; show unavailable/not supported instead. Document platform limitations and units.
- Memory must distinguish system-wide used/available memory from this process's resident/working-set memory. Do not confuse allocated virtual address space, RSS, VRAM, and engine-reported resource estimates.
- GPU usage must be sourced from a supported telemetry interface when available. If reliable GPU utilization cannot be obtained cross-platform, keep it explicitly unavailable and retain Godot's GPU frame-time measurement as a separate metric; do not present GPU frame time as GPU utilization.
- Keep the HUD readable, low-overhead, and toggleable. It should not require opening the console or emit repeated metric lines to the console.

**Profiler replacement and data boundaries**
- Remove or disable the old automatic/rolling profiler presentation that currently spams the console. Do not delete useful historical profiling notes or subsystem timing callsites merely because the old presentation is retired.
- Keep detailed subsystem instrumentation opt-in/developer-only and quiet by default. The HUD is a summary surface, not a replacement for Godot's Visual Profiler or a full trace profiler.
- Separate engine-provided counters, OS-derived system telemetry, and process-specific telemetry in code and in labels. Include availability/error handling for unsupported platforms and permission-restricted counters.
- Sample expensive OS telemetry at a lower cadence than frame presentation; cache the last valid reading and avoid querying platform APIs every rendered frame.
- Keep metric collection isolated behind a small service/interface so the HUD does not couple directly to OS-specific implementations or the Rust simulation core.
- Do not move graphics work into Rust. Keep Godot responsible for rendering metrics and HUD presentation; Rust tick timing may be exposed only where it can be measured accurately and cheaply.

**Validation gate**
- Confirm the HUD can be toggled and does not intercept editor/game input.
- Verify FPS and frame time against Godot's own debugger/monitor under a fixed test scene.
- Verify tick-time labels against the actual measured callback/tick boundaries.
- Cross-check system and process CPU/memory readings against OS monitoring tools. Check units, update cadence, and process identity.
- Test GPU telemetry on the supported development machine and document whether it is genuinely available; unsupported readings must display as unavailable rather than zero or a guessed value.
- Measure HUD/telemetry overhead with it enabled and disabled. No repeated console spam; no per-frame OS telemetry polling.
- Verify graceful behavior when counters are unavailable or return transient errors.

#### PR 10 (79): `0.03-10-79-PreAlpha` — Graphics diagnostics and performance baseline
**Status: in progress.**

Goal: establish repeatable, representative performance baselines and close the remaining performance-relevant graphics-foundation work for 0.03. This PR contains no advanced visual effects or cosmetic polish.

**Current baseline observation (user-reported; conditions not yet standardized)**
- Frame time: 2.38 ms.
- Video memory: 311 MB.
- RAM: 100 MB (the exact source/definition is not yet established).
- CPU and GPU statistics were unavailable in this capture.
- Treat these as an initial observation, not a controlled benchmark or a guaranteed target.

**Diagnostics and HUD implementation**
- Audit the existing Godot telemetry path. Enable `RenderingServer.viewport_set_measure_render_time()` for the main viewport and report measured rendering CPU time, frame-setup CPU time, and GPU render time where the active renderer/driver provides them.
- Keep total frame time, script/physics callback time, rendering CPU time, and GPU render time as distinct metrics. GPU render time is not GPU utilization; rendering CPU time is not total process CPU time.
- Keep system/process CPU utilization and OS process/system RAM unavailable unless a reliable platform-specific source is deliberately adopted. Do not relabel engine static memory or video-memory counters as process RSS or total system RAM.
- Position the F3 diagnostic panel below the editor's top-right toolbar, with a fixed gap and responsive behavior at smaller viewport sizes.

- Define repeatable benchmark workloads: empty/plane baseline, terrain and roads, camera movement, shadow-probe sweep, and representative editor interaction. Record viewport size, camera, resolution, lighting, and scene state.
- Record average FPS, frame time, low-percentile FPS or high-percentile frame time, and frame-time spikes. Keep consistency reporting lightweight and sample-based.
- Separate CPU frame/process time, physics/tick time, rendering CPU submission time, and GPU frame time where available. Never infer GPU execution time from CPU submission duration.
- Capture draw calls, visible objects, primitives, texture/video-memory estimates, and other useful engine counters where available.
- Establish a baseline on the current development hardware (RX 580 class target) without promising a fixed FPS independent of scene complexity. Use 100 FPS as a preferred target and 60 FPS as a practical sustained target for representative workloads, while treating edit responsiveness and p95/p99 spikes as equally important.
- Record road placement/drag latency and other expensive edit operations separately from steady-state FPS. A small local edit must not trigger a synchronous full-network rebuild as a long-term architecture rule.
- Audit and remove stale graphics diagnostics that are redundant, noisy, or misleading. Retain only controls that support a defined validation task.
- Keep Godot Forward+ and the conventional directional-shadow/PSSM baseline. No renderer replacement, software ray tracing, hardware-RT dependency, VSM, mesh shaders, Nanite-style virtualized geometry, advanced GI, volumetric clouds, or material frosting in 0.03.
- Produce a concise baseline report and identify the first measured bottleneck for 0.04. Do not pre-emptively implement every optimization in this PR.

**0.03 completion gate:** the daylight/material and conventional shadow baseline is usable; the in-game HUD reports honest, low-overhead frame/tick/CPU/GPU/memory telemetry with clear system-versus-process distinctions; repeatable performance captures exist; noisy legacy profiler output is retired; and advanced visual-polish work remains deferred.

### 0.04 terrain milestone: representation and edit pipeline
- Keep the Rust simulation/world layer authoritative for terrain samples and persistence; Godot owns brush interaction, preview, rendering, and collision presentation. Do not store terrain truth in a generated mesh or scene nodes.
- Use a chunked heightfield as the default representation for the initial editable terrain. The current Rust terrain already has a height-grid foundation; extend it with explicit sample spacing, world origin/extent, chunk coordinates, deterministic shared-edge ownership, revision/dirty-region tracking, and versioned save data. Only choose a voxel/volumetric representation if a concrete overhang/cave requirement appears.
- Make brush edits transactional: capture the before-state/delta, apply deterministic sample operations, increment affected chunk revisions, rebuild only dirty render/collision chunks, and push one undo record per user stroke/operation. Raise/lower, flatten, smooth, and grade should be separate operations over a shared brush sampler.
- Keep terrain rendering derived from authoritative chunks. Road placement, selection, terrain brushes, and future parcel tools must share one terrain ray-picking contract. Road cuts/fill and terrain blending remain a later integration stage, not an ad hoc side effect of drawing a road.
- Validate chunk seams, edge/corner edits, negative/world-bound coordinates, save/load, undo/redo, picking on slopes, and road/terrain alignment before terrain painting or advanced LOD work is added.
### PR 5 (59): `0.02-5-59-PreAlpha` — Editor panel usability and road-profile creation fixes
**Status: merged in PR #59.**

- Fix profile duplication failures caused by name collisions by generating a unique profile name against the current Rust-owned profile list. Keep the current form values as the duplicate's source.
- Add `+ Create New` as the final action in the Road-mode profile dropdown. It creates a new profile from the current editor values with a unique default name, then selects it for editing; it does not reassign existing road segments. Truncate long profile/category labels in the dropdown so the popup cannot grow beyond the panel.
- Close the Update Existing / Create Duplicate confirmation dialog immediately after either decision.
- Reduce the fixed toolbar and context-panel footprint. Keep the toolbar anchored; make the context panel a compact bounded window with a draggable title bar and viewport-edge clamping.
- Keep one scroll owner. Mouse-wheel scrolling should be consumed by the context ScrollContainer only while the pointer is over the compact panel, leaving the world viewport free elsewhere.
- Keep panel resizing and the visual redesign deferred to UI B in 0.05; the reusable editor architecture is scheduled separately in 0.03.
- Validate duplicate-name collisions, create-new from a road profile draft, dialog dismissal, panel dragging at viewport edges, small-window clamping, and wheel scrolling inside/outside the panel.

### PR 6 (60): `0.02-6-60-PreAlpha` — CanvasLayer UI coordinate API correction
**Status: merged in PR #60.**

- Fix the editor UI parse errors caused by calling `Control` methods on the root `CanvasLayer`. Read viewport dimensions through `get_viewport().get_visible_rect().size`.
- Read the mouse's canvas-global position through the actual panel Control (`context_panel.get_global_mouse_position()`) for title-bar dragging and drag motion.
- Keep the compact draggable panel behavior unchanged; this is an API-owner correction, not a UI redesign.
- Validate script parsing and panel placement/dragging in Godot 4.7.2.

### PR 7 (61): `0.02-7-61-PreAlpha` — Road cross-section and sidewalk geometry corrections

**Road-to-ground design constraints (added 2026-12-25)**

- Treat the road carriageway's vertical datum, the curb profile, and the terrain-edge transition as three related but independently defined parts of the road cross-section. Do not assume the terrain should simply meet the road mesh's outermost edge.
- The intended default visual is a road that sits very close to surrounding ground level, with the terrain rising gently toward the curb so the pavement reads as constructed into the landscape rather than floating above a flat plane. A small positive road-above-ground clearance is acceptable and often realistic; avoid a conspicuous continuous trench or embankment.
- The narrow transition from terrain to curb should be subtle at ordinary gameplay camera distances. It must not create a visible berm/ridge, sharp dark seam, or obvious strip of exposed underside. Close inspection may reveal a modest shoulder/edge treatment.
- Keep the transition geometry/material separate from the curb, sidewalk end-cap, road surface, and terrain itself. The edge treatment should eventually support distinct finishes such as compacted dirt, gravel, sand, grass/soil, or patched/messy asphalt. It must be possible to vary this treatment by road profile or road segment without changing the core curb geometry.
- PR 7 should establish and document the shared cross-section coordinates and a clean interface/ownership boundary for this future transition, but must not fake terrain deformation by extending curb or sidewalk meshes into the ground. The current flat terrain and missing terrain persistence make actual ground shaping a later dependency.
- Do not bake the terrain transition into road elevation. Future player controls must distinguish (a) road elevation mode/grade, which positions the road in world space, from (b) road height relative to local ground, which adjusts the road's construction datum above/below sampled terrain. The latter should default to a small near-level offset and be editable independently once terrain-aware road tools exist.
- The eventual terrain operation should blend the ground toward the road edge over a short, configurable lateral distance, with a small default vertical change and a smooth falloff. The blend width, height/offset, and edge material/treatment should be independently tunable. It should update only affected terrain chunks and preserve the authoritative terrain samples; it must not be a renderer-only skirt.
- Bridges, tunnels, retaining walls, deep cuts/fills, and large embankments are separate future road/terrain cases. The subtle shoulder transition described here is for ordinary at-grade roads, not a universal solution for elevated infrastructure.

**PR 7 validation additions**
- Verify the cross-section exposes consistent road-edge, curb, and terrain-transition reference positions on straight and curved segments, including asymmetric profiles and one-way roads.
- Confirm the curb and sidewalk end-cap remain independent surfaces; no geometry is stretched or repurposed as a terrain skirt.
- Use a temporary visual prototype if needed to judge the near-level default and transition scale, but keep authoritative terrain edits out of this PR until terrain data/rendering/picking are ready.

**Status: planned; geometry and mesh validation required.**

- Add the missing solid outer sideline to every one-way road, for both A-to-B and B-to-A travel and for one or multiple lanes.
- Replace the temporary stretched-texture curb with a real curved/beveled curb profile. Keep curb geometry and material independent from the road and sidewalk surfaces.
- Add a separate, untextured, near-vertical 90-degree sidewalk end-cap/anti-leak wall at exposed sidewalk ends. It must close the currently floating far-side sidewalk edge and provide a stable future building-foundation alignment boundary; it is not the visible curb.
- Sidewalk expansion joints are deferred and should remain absent until a dedicated joint texture or authored geometry treatment is ready.
- Resolve the shoulder/sidewalk overlap by defining one authoritative cross-section order and computing every surface, curb, and end-cap from it.
- Preserve one optional sidewalk and shoulder per side and the current asymmetric/one-way profile semantics.
- Keep future terrain blending and smooth road-end termination out of this geometry-only patch unless the terrain dependency is ready; do not use permanent crude end walls as a substitute for terrain integration.
- Add regression coverage for one-way edge lines, both sidewalk sides independently, no-sidewalk roads, shoulder combinations, curb dimensions, mesh winding/normals, and segment/junction transitions.

### PR 8 (62): `0.02-8-62-PreAlpha` — Road materials, markings, and material selection
**Status: planned; visual diagnosis required before tuning.**

- Add independent road-surface and sidewalk-surface selectors to road profiles. Populate them from an authoritative material catalog of available materials (currently asphalt and concrete), not hardcoded dropdown options.
- Keep stable material IDs/resource references and define a visible, deterministic fallback for missing or obsolete material IDs.
- Reserve separate curb and median material slots until those components have real material definitions; do not expose nonfunctional selectors.
- Diagnose and correct the overly dark sidewalk using source albedo, sRGB/linear import settings, normal/ORM interpretation, material response, and lighting. Do not conceal a source/import issue with arbitrary tint alone.
- Increase white/yellow marking readability while retaining integration with asphalt grain, normal, and roughness. Compare pigment, asphalt blend weight, roughness/normal contribution, and lighting at close and overview distances. Avoid a flat decal-like result.
- Tune concrete anti-tiling independently from asphalt; preserve shared PBR maps and physically meaningful world scale.
- Audit source material licenses/attribution, texture dimensions, channel packing, mipmaps, GPU compression, and memory budgets. Keep shared material resources rather than per-road copies.
- Preserve geometry-defined marking shapes and keep paint appearance in the shared overlay/material path. Keep wear masks dormant until a concrete wear feature is scheduled.

### PR 9 (64): `0.02-9-64-PreAlpha` — Resolve concrete material merge conflict and resource parse failure
**Status: in progress.**

- Replace the conflicted concrete ShaderMaterial resource with one valid Godot resource definition; remove all Git conflict markers.
- Preserve the directional brushed-concrete configuration: 2 m × 2 m metric mesh UVs, road-aligned mapping, and stochastic tiling disabled by the shader default.
- Keep normal mapping and AO disabled until the texture basis and packed ORM channels are audited.
- Remove stale texture UID declarations while retaining their canonical `res://` paths, eliminating non-fatal invalid-UID warnings without changing the texture assets.
- Keep the already-landed bridge UV orientation and sidewalk-joint removal intact; do not rewrite unrelated road geometry in this repair.
- Verify that the material parses and loads in Godot, then run the standard Rust/Godot/manual validation workflow.

### PR 10 (65): `0.02-10-65-PreAlpha` — Bind the concrete albedo texture
**Status: in progress.**

- Explicitly bind `concrete/default/albedo.png` to the shared road-surface shader's `albedo_texture` uniform in the concrete ShaderMaterial resource.
- Preserve the existing 2 m × 2 m mesh-UV mapping and directional brush orientation.
- Keep normal mapping and AO disabled pending their separate audit.
- Confirm the material has explicit albedo, ORM, and normal texture bindings; the shader's default-white albedo fallback must never silently stand in for the concrete source texture.

### PR 12 (67): `0.02-12-67-PreAlpha` — Baseline lighting, PBR calibration, and graphics controls
**Status: merged in PR #67; baseline follow-up tracked in PR 13 (68).**

- Establish a deliberate baseline environment: world/sky contribution, directional sunlight, ambient/indirect fill, and consistent exposure/tonemapping. Avoid using unlit materials or arbitrary emission as substitutes for a functioning lighting setup.
- Add a compact Graphics section to the editor toolbar. Include independent debug checkboxes for sunlight, directional shadows, sky ambient, SSAO, depth fog, and tone mapping; all components are enabled by default, and toggles must change the live scene without restarting.
- Add a generic daylight sun-position slider spanning sunrise to sunset. Move the directional light along a simple fixed-tilt sky path, clamp elevation above the horizon, and update the procedural sky sun consistently. Defer latitude/longitude, seasons, time simulation, and night lighting.
- Add a repeatable neutral-daylight material test scene or test setup with representative road asphalt, brushed concrete sidewalk/curb, markings, and neutral reference surfaces. Keep camera, exposure, and lighting fixed for material comparisons.
- Calibrate albedo response under that baseline. Compare source textures to rendered surfaces while accounting for sRGB import, albedo tint, roughness, normal response, and ambient occlusion; audit texture channel conventions before enabling normal/AO maps.
- Ensure concrete remains a neutral light grey rather than becoming warm/brown, and remains legible in both direct sun and indirect/shadowed conditions without relying on excessive albedo multipliers.
- Document the baseline lighting/exposure values so future material authoring and asset reviews use the same reference conditions.
- Treat this as a high-priority rendering foundation: it should precede detailed visual polish and inform vehicle, building, terrain, and citizen material work.

### PR 13 (68): `0.02-13-68-PreAlpha` — Correct ambient lighting and remove depth fog
**Status: merged in PR #68.**

- Set the serialized environment ambient source to Godot's `Environment.AMBIENT_SOURCE_SKY` value (2). Value 3 is `AMBIENT_SOURCE_DISABLED`; the prior scene therefore disabled ambient lighting despite the sky being present. Keep the existing runtime toggle using the named enum constants.
- Remove depth fog from the scene and Graphics panel. It was visually unacceptable in the user's test and is not required for the baseline.
- Keep the current directional light, two-split PSSM shadows, SSAO, tone mapping, procedural blue sky, and daylight slider unchanged. Do not add a custom lighting path, sun disc, or more aggressive light-energy tuning in this correction.
- Re-test that sky ambient is enabled at startup, disabling it darkens the scene, and directional sunlight visibly contributes to surface illumination. Confirm the slider still moves the light and the sky remains a useful blue visual reference.
- Record the user's report that the existing SSAO/shadow setup reduces FPS but remains stable. Profile GPU frame time later before deciding whether to tune or replace either effect.

**Deferred lighting research (not part of this PR):**
- Benchmark the current directional-light/PSSM baseline before evaluating stable cascades, cascade distribution/distance, adaptive shadow resolution, PCF/filtering alternatives, contact shadows, or other shadow representations.
- Separate GPU costs for shadow-map generation, lighting evaluation, filtering, and scene/overdraw complexity. Use identical scene, camera, viewport, and workload; measure GPU frame time and frame-time percentiles, not only CPU time or average FPS. Keep 1080p/60 FPS on the RX 580 as a target to measure against, not an assumed result.
- Explore Rust/math only for supporting data such as city-scale visibility, occlusion, or precomputation if profiling shows a useful opportunity. Godot's GPU renderer remains responsible for per-pixel lighting and shadowing; do not move software shading or per-pixel shadow work onto the CPU or bridge large per-frame lighting buffers.

### Deferred intersection milestone
**Status: moved to the first implementation PR of update 0.04 so the new 0.03 graphics foundation can be completed first.** See the expanded roadmap below.

## Later release work — expanded milestone roadmap

The project should progress through substantial, coherent updates rather than a sequence of tiny version bumps or a direct jump from 0.04 to 0.1. Each update groups several PRs that establish a usable foundation and validate it before the next major dependency is started. The GitHub PR number placeholders are intentionally unresolved until branches/PRs are created.

### 0.03 — graphics and rendering foundation

Goal: establish a reliable, measurable daylight and shadow baseline before detailed asset polish. This is a major graphics update, not a visual redesign or a custom renderer.

#### PR 1 (69): `0.03-1-69-PreAlpha` — Initial directional lighting baseline
**Status: merged; visual test failed and the terrain culling regression is corrected in PR 2.**

- Keep Godot Forward+ and its GPU-native physically based spatial-material pipeline. DirectionalLight3D supplies parallel sunlight rays along its local -Z axis; Godot evaluates diffuse/specular response from surface normals and material properties.
- Retain the existing two-split PSSM shadow-map baseline initially. Validate that both road and terrain receive direct sunlight and cast/receive real geometric shadows before considering changes to cascade count, resolution, filtering, or representation.
- The initial PR attempted to change terrain face culling based on a Rust winding/normal test. User testing showed this setting culled the terrain from above; PR 2 restores the previously validated setting. The Rust test now checks upward normals only and makes no rasterizer winding claim.
- Add a reversible neutral, fully lit StandardMaterial3D diagnostic override for road and terrain, plus a temporary 4 m test pillar that provides an unmistakable shadow caster. This isolates light/normal/shadow behavior from albedo, ORM, and normal-map authoring; it is a diagnostic control, not a permanent material replacement.
- Make the sun slider's direction convention explicit and ensure its rotation changes the incident angle on horizontal ground. Morning/evening should produce low-angle light and long directional shadows; noon should produce stronger direct exposure and shorter shadows. The sky's sun reference should follow the DirectionalLight3D.
- Calibrate direct sunlight against sky ambient so sunlight is the dominant daytime source while ambient remains a restrained fill. Keep the neutral diagnostic path available until the normal road and terrain materials pass the same checks.
- Verify shadow casting on terrain and road geometry, not just small changes to normal-map highlights. Check face orientation, shadow-caster settings, material shadow reception, light direction, and camera/light culling independently.
- Document the selected method: GPU PBR direct lighting; depth shadow maps; two-split PSSM for near/far coverage. Do not move per-pixel lighting or shadow work into Rust.
- Keep performance scope conservative. Record baseline GPU frame time and compare the same scene/camera/workload before changing SSAO or shadow quality. The RX 580 1080p/60 FPS target remains a measured goal, not an assumed result.
- Deferred research remains separate: stable cascades, cascade distribution, adaptive resolution, PCF alternatives, contact shadows, and Rust-side visibility/occlusion support only if profiling justifies it.

**PR 1 validation status**
- The user's Godot test showed that the terrain culling change was incorrect and that the neutral override did not produce convincing illumination. PR 1 was merged as an initial baseline, but its visual acceptance gate was not met. PR 2 corrects the terrain visibility regression and adds a controlled material/lighting test rig before further lighting changes.


#### PR 2 (70): `0.03-2-70-PreAlpha` — Terrain visibility correction and lighting diagnostics
**Status: merged; diagnostic cube was not visible in the user's runtime and did not establish lighting behavior.**

- Restore terrain material `cull_mode = 1`, the setting confirmed by runtime testing to show terrain from above.
- Replace the misleading winding assertion with a narrow Rust test that verifies flat terrain vertex normals point upward.
- A primitive test cube/material selector and optional city-isolation controls were added, but the user could not see the cube and did not find it useful as a road-material test. PR 3 removes this rig; do not reintroduce it.
- Keep only the small reversible neutral override on the actual generated road and terrain meshes as an optional diagnostic. It is not the primary deliverable or a substitute for working material maps.
- PR 2 did not fix direct sunlight or establish correct geometric shadow behavior. Those remain open until tested on the actual road and terrain.

#### PR 3 (71): `0.03-3-71-PreAlpha` — Road material maps and geometry integration
**Status: merged.**

**Priority order**
1. Make the existing albedo, normal, and ORM maps work as one coherent PBR material set on the actual generated road, sidewalk, curb, and marking geometry.
2. Correct geometry normals for graded road strips and paint overlays; do not hardcode upward normals where the road surface slopes.
3. Generate tangent bases from the exact UVs and normals supplied to each generated surface. Tangents must match the texture coordinate system used by the shader.
4. Preserve continuous asphalt/marking texture placement with world-XZ UVs authored into the mesh; keep directional concrete on road-aligned metric UVs. The shader samples mesh UVs in both cases, so tangent generation and texture projection agree.
5. Enable concrete's existing normal and AO maps with a restrained normal strength. Preserve the asphalt map set and stochastic tiling, then verify the ORM convention (R=AO, G=roughness, B=metallic) and correct import color spaces (albedo sRGB; normal/ORM linear with normal-map import for the normal texture).
6. Recheck direct sunlight and geometric shadows on the real road and terrain after material/geometry integration. Do not make a lighting success claim from neutral overrides or shader highlights alone.

**Explicitly backburnered**
- Detail albedo and detail normal layers are deferred until the base maps, normals, tangents, and lighting work reliably. They remain a high-priority follow-up, not part of this PR.
- Additional height/displacement maps, parallax, extra wear textures, and material-specific texture sets are not required for this correction. Keep the existing shared wear-mask hook dormant until the base pipeline is stable.
- No primitive test cube, standalone test station, or city-isolation UI. The road and terrain are the rendering test surfaces.

**Implementation notes**
- Road asphalt and painted overlays use world-XZ values stored in mesh UVs to preserve continuity across road segments and junctions.
- Concrete and sidewalk use road-aligned metric UVs. Their normal maps must use tangents generated from those UVs, not a world-XZ tangent basis.
- Rust remains responsible for authoritative generated road positions and surface normals; Godot's SurfaceTool generates tangents from the received arrays at mesh-build time.
- Keep Godot Forward+ GPU PBR, DirectionalLight3D, and the existing two-split PSSM baseline. Do not move per-pixel lighting or shadow calculations into Rust.
- Keep the neutral override only as a secondary diagnostic on actual generated surfaces.

**PR 3 validation gate**
- `cargo verify` and bridge/simulation tests pass.
- Godot 4.7.2 project refresh, GDExtension rebuild, and GDScript/shader/resource parsing succeed.
- Asphalt albedo, normal, and ORM all visibly contribute on real road geometry; no unexpected blackening, flat normal response, or channel/color-space errors.
- Concrete normal and AO maps visibly contribute on sidewalks, shoulders, and curbs without distorting the directional brushed pattern.
- Graded road surfaces and markings shade consistently across slopes and curves; no hardcoded-upward-normal artifacts.
- Tangent generation succeeds for all surfaces that use tangent-space normal maps. Verify UV and normal array counts before generation.
- Texture continuity is checked across long straight segments, curves, segment joins, and junctions.
- Morning/noon/evening sun positions produce visibly different direct illumination and geometric shadows on road and terrain. Disabling the sun removes direct contribution without erasing sky fill.
- Compare GPU frame time before/after tangent generation and material sampling on the same scene and camera. Do not add detail-map samples in this PR.


#### PR 4 (72): `0.03-4-72-PreAlpha` — Face-culling investigation and lighting baseline
**Status: merged; its culling changes were reverted by corrective PR #73 after user testing. Direct lighting remains unresolved.**

- The shared road shader remains `cull_disabled`; do not enable back-face culling until asphalt, concrete/sidewalk, curb, cap, and marking surface winding has explicit checks and visual verification.
- Terrain remains on its previously validated material culling setting. Terrain texture maps and terrain material integration stay in the separate terrain PR.
- The sun's local `-Z` emission direction and slider sign were inspected. Do not reverse the direction or increase light/ambient energy without a controlled result.
- Keep Godot Forward+ GPU PBR and the current two-split PSSM baseline while diagnosing the direct-light response.
- The dim/muddy normal-material result remains an open issue. A shader-versus-native-PBR comparison is the next diagnostic, not another speculative lighting adjustment.

#### PR 5 (74): `0.03-5-74-PreAlpha` — Native PBR road-lighting comparison
**Status: merged.** The user tested the toggle; it changed only the road and did not break anything, but produced no meaningful lighting improvement. It was superseded by PR 6.

- The diagnostic applied a neutral native `StandardMaterial3D` override to the generated road mesh only.
- It did not alter the road geometry, terrain, camera, environment, sun, or shadow settings.
- Do not retain the comparison as a permanent graphics feature; it did not isolate a useful cause of the dim/muddy result.

#### PR 6 (75): `0.03-6-75-PreAlpha` — Road winding, culling, and lighting baseline correction
**Status: merged.** User testing reports a substantially brighter scene. Grass may need material tuning; the visible road/terrain gap is deferred to road/terrain integration. Shadow behavior still needs a repeatable caster test.

- Corrected generated road and terrain triangle winding, then enabled back-face culling for the opaque road and terrain surfaces.
- Applied the candidate asphalt and concrete color calibration from the reviewed external patch.
- Raised procedural sky energy and reduced direct sun energy.
- Enum correction recorded during PR 11 (80): `ambient_light_source = 3` means `AMBIENT_SOURCE_SKY` in Godot 4.7 (value 1 is disabled; value 2 is constant color). The scene already uses sky ambient by default. With sky contribution at 1.0, the separate ambient color/energy values do not control the sky-derived ambient illumination.
- The neutral native-PBR comparison was removed because it did not materially change the user's result.

#### PR 7 (76): `0.03-7-76-PreAlpha` — Shadow test tools and PSSM controls
**Status: merged.** The probe tool and live PSSM tuning controls are now part of the graphics baseline.

**Implementation**
- Add a simple 2 m editor-only shadow probe cube accessible from the Editor tools panel in every editor mode. The user selects asphalt, concrete, or neutral grey, enables placement, and left-clicks terrain to place a shadow caster.
- Show a translucent cyan placement ghost at the terrain hit point. The ghost must not cast shadows; placed cubes must cast shadows.
- Provide a Clear button. Probe objects are temporary session tools, not city entities and not serialized into saves.
- Add Graphics-panel controls for directional shadow maximum distance and the near PSSM split fraction. Keep the existing two-split PSSM mode and current scene defaults until visual testing establishes a better balance.
- Keep the floating-road shadow gap assigned to the later road/terrain transition work. Do not hide it by distorting shadow bias, distance, or cascade settings.

**Distance-based shadow strategy**
- Use DirectionalLight3D maximum shadow distance to bound the camera region requiring directional shadow maps. Tune it against the actual camera zoom range and city visibility needs.
- Tune PSSM near/far split placement to preserve useful close-range resolution without wasting most of the shadow map on an unrepresentative near slice.
- For future city-scale rendering, combine geometry LOD/HLOD and distance-based visibility with deliberate shadow-caster policy. Prefer simplified shadow proxies or lower-detail LODs for distant assets where their silhouettes still matter; omit distant shadow casting only where the visual contribution is negligible.
- Do not assume visibility-range culling alone is a shadow LOD system. Avoid abrupt shadow popping, missing silhouettes, and a visible cutoff ring.
- Benchmark shadow-map generation and GPU frame time separately from CPU scene processing. Do not move per-pixel lighting/shadow work into Rust.

**Validation gate**
- Godot 4.7.2 project refresh, GDScript parsing, and scene/resource loading succeed.
- Place multiple cubes at increasing distances from the camera. Verify the placement ghost follows terrain picking, does not cast a shadow, and is hidden over UI; placed cubes cast and receive shadows.
- Verify material selection changes only the cube material, Clear removes every placed probe, and Escape exits placement without leaving the UI button visually pressed.
- Sweep the directional shadow maximum distance and near-split fraction. Inspect sharpness, split transitions, fade behavior, and cutoff at multiple camera zooms and morning/noon/evening sun positions.
- Record GPU frame time and compare identical camera/workload settings before and after any later shadow LOD change.
- Keep terrain texturing and the floating road/terrain edge transition out of this PR.



#### PR 11 (80): `0.03-11-80-PreAlpha` — Shared world-rendering foundation
**Status: planned.**

Goal: establish the reusable rendering infrastructure that Road and Terrain work will build on. This is the architectural replacement layer, not a renderer rewrite for its own sake. Keep Godot Forward+ and the existing GPU PBR pipeline.

- Define a shared world-rendering contract between authoritative Rust world data, bridge extraction, and Godot presentation. Rust owns simulation/world truth and deterministic geometry inputs; Godot owns scene resources, GPU meshes, materials, visibility, and rendering.
- Establish spatial render-region/chunk ownership and stable world-space bounds that can be shared by roads, terrain, and later buildings/props. Keep logical world identity independent of currently resident render regions.
- Define a common lifecycle for generated render data: request/build, validate, stage, upload/assign, retain previous valid representation, retire obsolete representation. Failed or stale builds must not blank valid geometry.
- Separate CPU geometry preparation from Godot resource creation and GPU upload. Background work may produce plain owned data only; Godot object/resource mutation stays on the main thread unless explicitly documented as thread-safe. Stage large uploads over frames where needed.
- Add dirty-region invalidation and revision tracking so local edits do not imply global rebuilds. Define dependency expansion for geometry that crosses region boundaries, especially road junctions.
- Establish bounded working-set and residency hooks: active regions, retained-but-hidden data, eviction eligibility, and instrumentation. Do not implement a full streaming system before terrain's data model requires it.
- Define shared material/resource ownership and reuse conventions. Avoid per-segment/per-chunk material duplication; do not introduce a large material catalogue or final texture treatment here.
- Provide low-overhead counters/events for region count, resident mesh count, vertices/indices, rebuild reason, CPU preparation time, upload/assignment time, and memory estimates. Feed the PR 8/9 diagnostics rather than creating another profiler.
- Keep this incremental: prove the contracts with a minimal test region and one existing renderer path before migrating both roads and terrain.
- Document thread-safety boundaries, stale-result rejection, region-boundary ownership, and fallback behavior.

**Validation gate**
- A small world region can be built, replaced, invalidated, and retired without losing the last valid visible mesh.
- Stale asynchronous results cannot overwrite newer revisions.
- Local invalidation touches only the expected regions; boundary-crossing geometry updates all dependent regions consistently.
- No Godot Object/Resource API is called from unsafe worker-thread contexts.
- Resident render data remains bounded in a controlled camera/world movement test; no premature promise of full streaming support.
- Existing road and terrain visuals remain unchanged while the shared foundation is introduced behind the current renderers.

#### PR 12 (81): `0.03-12-81-PreAlpha` — Road and terrain renderer migration
**Status: planned.**

Goal: move the current road and terrain presentation paths onto the shared rendering foundation before 0.04 road authoring or 0.05 terrain authoring expands their complexity. This PR replaces the current ad-hoc renderer implementations while preserving their existing geometry and visual behavior.

- Migrate the road renderer away from its single global revision-triggered full-network ArrayMesh rebuild. Partition road presentation into spatially bounded render regions, retain batching within each region, and rebuild only dirty regions plus explicitly dependent neighbors.
- Keep junction geometry coherent across region boundaries. Define deterministic ownership or shared boundary treatment so intersections, markings, sidewalks, curbs, and caps neither crack nor duplicate.
- Migrate terrain's existing chunk renderer onto the same region lifecycle, revision/invalidation, resource ownership, and instrumentation contracts. Preserve the current terrain chunk data, LOD index buffers, and validated dirty-chunk behavior; do not redesign the terrain data model here.
- Preserve shared materials and multi-surface batching. Avoid one MeshInstance per road segment or one material instance per surface/chunk without measured need.
- Keep previous meshes visible while replacement data is prepared. Build CPU-side arrays off-thread only where safe; perform Godot mesh/resource creation and assignment on the main thread, staging uploads if measurements show spikes.
- Add safe handling for removed regions/chunks, empty geometry, failed builds, out-of-order revisions, and save/load reconstruction.
- Keep current road/terrain materials, UVs, normals, tangents, winding, culling, and lighting behavior unless a correctness defect is directly caused by migration. No new surface detail, wear, or cosmetic material work.
- Remove duplicated road/terrain rebuild lifecycle code where the shared abstraction genuinely fits, but do not force unrelated terrain and road geometry into one generic mesh generator.
- Compare before/after frame-time distributions, edit latency, CPU geometry time, upload time, draw calls, visible regions, resident meshes, and memory on fixed scenes. Ensure the migration does not trade a lower rebuild cost for unbounded draw calls or memory.

**Validation gate**
- Road edits update only affected spatial regions; unchanged regions retain their mesh/resource identity.
- Terrain edits continue to rebuild only dirty chunks and preserve existing LOD behavior.
- Roads, intersections, sidewalks, markings, and terrain render continuously across region boundaries.
- No visible blanking while rebuilding; stale data is rejected; removed data is retired safely.
- Save/load and editor startup reconstruct identical presentation.
- Benchmark local and large edits separately; document any remaining main-thread upload spikes and their measured cause.

**0.03 completion gate (revised):** PRs 8–9 establish trustworthy performance instrumentation and baselines; PR 10 establishes the shared renderer lifecycle and spatial/residency contracts; PR 11 migrates the existing road and terrain renderers onto that foundation. The 0.03 graphics foundation is complete only when the next road and terrain milestones can add geometry/editing features without extending the legacy global-road-rebuild path or inventing a second rendering architecture.

### 0.04 — road authoring and editor foundations

Goal: finish the road-authoring foundation and establish a reusable editor architecture before terrain, parcels, and zoning add more tools. This milestone is about systems and workflows, not a visual redesign.

#### PR 1 (future GitHub PR): `0.04-1-[GitHub PR]-PreAlpha` — Topology-aware intersections and live preview
- Replace provisional junction surfaces with topology-aware intersection boundaries and robust polygon triangulation. Preserve concave inner corners and intended road footprints.
- Support acute and near-tangent approaches, unequal widths/lane counts, T-junctions, multi-arm junctions, overlapping roads, multiple crossings, endpoint-adjacent intersections, and nearby intersections.
- Generate continuous lane connections and correct center/edge marking clearances from each approach's profile and travel direction.
- Make intersections own curb returns, sidewalk transitions, crosswalks, stop bars, turn arrows, and other junction-specific markings.
- Use one deterministic intersection result for both ghost preview and commit. Invalid or ambiguous results must not partially mutate the road graph.
- Give junctions a dedicated multi-direction material/UV mapping solution rather than relying on the current provisional world-XZ mapping.
- Profile continuous preview recalculation and keep interaction responsive without stale previews or unstable graph mutation.
- Add regression and visual coverage for topology, geometry, markings, sidewalks, curbs, and save/load.

#### PR 2 (future GitHub PR): `0.04-2-[GitHub PR]-PreAlpha` — Road geometry and advanced curve editing
- Consolidate shared curve evaluation, derivatives/tangents, arc length, closest-point queries, splitting, intersection primitives, and serialization before adding more curve families.
- Keep simple click-and-drag editing distinct from complex select-then-manipulate handles. Simple drag uses a stable quadratic Bézier control point and must avoid endpoint warping.
- Complex editing selects/highlights without moving the road, then reveals normally hidden handles; handle dragging edits the same authoritative road data.
- Add cubic Bézier curves and circular arcs only after every shared geometry query, intersection operation, split, save/load path, and renderer supports them.
- Define circular arcs from endpoints plus a radius handle; dragging changes radius and bend side, and geometry follows only the selected arc, never a full circle. Define degenerate/impossible-radius behavior and optional subtle circle/center guide.
- Add a dedicated arc-creation tool, consistent curve-type selector/handles, and a circle/roundabout tool after arc support is complete.
- Continue the Cities: Skylines / Move It! interaction research in `ROAD_EDITING_DESIGN.md`; retain both editing workflows rather than silently replacing one with the other.

#### PR 3 (future GitHub PR): `0.04-3-[GitHub PR]-PreAlpha` — Persistent IDs and save integrity
- Audit `Sim::spawn_civ_at_node` and all callers so persistent road node/segment IDs are resolved through lookup tables, never assumed to be dense vector indices.
- Audit simulation and bridge APIs for remaining persistent-ID/storage-index assumptions.
- Add sparse-ID and post-compaction regression tests at every corrected API boundary.
- Add household save cross-reference validation when household work resumes: unique household IDs; every member ID is alive; each living citizen's household field agrees with household membership; both representations agree in both directions.
- Preserve save migrations and explicit compatibility checks. Keep simulation events disabled until separately scoped; they are not part of this PR.

#### PR 4 (future GitHub PR): `0.04-4-[GitHub PR]-PreAlpha` — Road profile templates and portability
- Keep profile IDs stable and profile collections authoritative within each save.
- Copy a small set of built-in templates into new cities; existing saves retain their own profile collection.
- Add optional profile import from another save and export to game-wide persistent profile storage.
- Keep profile display name/category as presentation metadata only; category must never constrain width, lanes, direction, speed, or materials.

#### PR 5 (future GitHub PR): `0.04-5-[GitHub PR]-PreAlpha` — Editor architecture A: modular tool framework
- Establish a durable editor architecture before adding Terrain, Parcel, Zoning, and Building tools. New tools should plug into shared systems rather than copy/paste mode-specific behavior.
- Define a consistent tool lifecycle and registration/activation contract: enter, exit, update, preview, cancel, commit, and cleanup.
- Separate tool-specific behavior from shared editor services such as input ownership, selection, snapping, world picking, viewport interaction, and contextual UI hosting.
- Establish reusable context-panel, property-editor, and inspector building blocks. Panels should consume authoritative snapshots and call explicit Rust/bridge operations; UI controls must not become a second source of simulation data.
- Define common undo/redo and transaction interfaces so each tool can contribute operations without owning a separate incompatible history system.
- Keep keyboard focus, shortcut routing, Home/no-tool behavior, Escape cancellation, and tool switching consistent across tools.
- Preserve direct manipulation and precise numeric controls as two interfaces to the same underlying data.
- Keep the framework small and concrete: demonstrate it by migrating at least one existing tool and implementing a second small tool/action through the same contracts. Avoid speculative plugin systems or abstraction without a working use case.

#### PR 6 (future GitHub PR): `0.04-6-[GitHub PR]-PreAlpha` — Road editor interaction polish
- Keep the prototype editor functional while fixing stale shortcut hints and outdated interaction instructions.
- Plan the future Build toolbar relationship for Road mode and preserve Alt+R until the toolbar supersedes it deliberately.
- Reconcile `roadmap.md` against source without deleting historical reasoning; move resolved work to completed history and retain explicit deferrals.
- Add a configurable node render radius independent of picking radius. Experiment with distance/cursor-aware shrinking, fading, or dithering as a subtle visual culling technique. Do not reduce picking radius or implement the effect without a dedicated visual comparison.
- Keep debug-path visibility overrides and mode-specific node visibility correct.
- Apply the shared editor architecture to the remaining Road interactions where practical, rather than creating a parallel Road-only framework.

**0.04 visual target:** editor architecture and road authoring should feel coherent and predictable, but the UI may remain visually utilitarian. Establish rendering hooks and shared presentation conventions that later milestones can improve; do not mistake this milestone for the full visual overhaul.
 

**0.04 performance architecture — shared constraints for PRs 1–2**
- Preserve the current batched road-mesh approach, but move toward spatially bounded batches and dirty-region rebuilds when measurements justify the boundary design. Do not create one scene node per road segment.
- Keep topology/geometry authoritative in Rust and rendering/upload in Godot. Prepare CPU geometry off the main thread only where data ownership and Godot API constraints permit; stage mesh upload/replacement on the main thread.
- Keep the previous valid mesh visible until its replacement is ready. A local edit must not synchronously rebuild the entire road network.
- Define chunk-boundary ownership for intersections and road geometry before implementing spatial batching; a junction crossing a chunk boundary must not crack, duplicate, or disappear.
- Measure blocking edit latency, frame-time tails, geometry extraction, mesh construction, upload/assignment, draw calls, and memory separately. Async preparation does not guarantee asynchronous GPU upload.
- Treat this as an implementation constraint, not a new standalone graphics milestone. If PR 1/2 do not contain renderer changes, schedule chunking as a follow-on 0.04 PR based on PR 9's measurements.

### 0.05 — terrain foundation and terrain authoring

Goal: replace the flat ground placeholder with a real, editable terrain system. This update must deliver both the underlying terrain and a usable in-world terrain tool; a renderer-only terrain pass does not complete the milestone.

#### Large-world map scale target

Terrain work must establish a path to substantially larger playable maps, not merely replace the current small test terrain.

- **First large-map target: 16 × 16 km** (16,000 × 16,000 m).
- **Casual-mode eventual maximum: 80 × 80 km** (80,000 × 80,000 m). This is the long-term upper bound for ordinary map creation, not a requirement that every terrain sample be resident or rendered simultaneously.
- **Developer mode:** allow map dimensions beyond the casual limit through an explicit configurable override. Do not impose the casual cap on internal testing, procedural generation, or stress tests.
- These are world extents, not a promise of uniform high-resolution storage across the entire map. A naïve dense heightfield at the current sample spacing would scale prohibitively (the 80 km square contains roughly 24,400 times the area of the current 512 m square). The terrain design must therefore account for chunk streaming/residency, distance-based resolution/LOD, bounded active working sets, and memory budgets from the outset.
- Keep world coordinates and stable chunk coordinates independent of loaded/rendered chunks. Map expansion, camera travel, editing, save/load, and deterministic sampling must not depend on a chunk being currently resident.
- Define and validate the trade-off between near-field detail and far-field coverage. Prefer high detail near the player and progressively coarser representations at distance; avoid committing to one fixed global sample spacing if it makes the target sizes impractical.
- The 16 km target should be exercised as a real integration/performance target during 0.05. The 80 km casual ceiling and developer-mode extension remain scalability gates that may be completed incrementally after the initial terrain milestone; do not claim them supported until generation/loading, navigation, rendering, editing, and save behavior have been tested at scale.


#### PR 1 (future GitHub PR): `0.05-1-[GitHub PR]-PreAlpha` — Terrain data model, chunking, and persistence
- Research and select a terrain representation suitable for sculpting, roads, save/load, and large maps. Compare chunked heightfields against alternatives; prefer a heightfield unless a demonstrated requirement needs more.
- Define world scale, height range, sample spacing, chunk dimensions, boundary ownership, coordinate transforms, and deterministic sample access before implementing brushes.
- Define map extents and map-size policy alongside the terrain coordinate model: support the 16 × 16 km first large-map target, reserve the 80 × 80 km casual-mode ceiling, and provide a developer-mode override beyond it. Do not equate map extent with fully resident terrain data.
- Select chunk dimensions, sample density, and storage/residency strategy with the 16 km target in mind and a credible path to 80 km; document memory estimates at near-, mid-, and far-field resolutions.
- Add terrain storage with stable chunk coordinates, deterministic chunk-edge sampling, safe map-boundary behavior, and versioned serialization/migration.
- Keep terrain data authoritative in the simulation/world data layer; rendering meshes and editor previews are derived data.
- Add tests for sample lookup, chunk edges/corners, negative coordinates if supported, map bounds, serialization round-trips, and old-save migration.
- Define empty/new-city terrain initialization so existing flat-map behavior remains a valid starting state.

#### PR 2 (future GitHub PR): `0.05-2-[GitHub PR]-PreAlpha` — Terrain renderer and chunk mesh foundation
- Replace the single flat plane with terrain generated from the authoritative terrain data.
- Generate chunk meshes with consistent normals, UV/world mapping, material assignment, and watertight shared boundaries.
- Add terrain-aware ray picking shared by road placement, selection, snapping, and terrain editing. Validate map edges, steep terrain, near-parallel rays, and misses; return no hit when terrain is not intersected.
- Establish a simple distance-based terrain LOD strategy and crack-free transitions between neighboring chunks; begin with a small, validated number of levels.
- Make terrain LOD/residency useful for large maps: keep high-resolution chunks around the active area, progressively coarsen distant terrain, and load/unload chunk data without changing stable world coordinates or producing visible/collision seams. Validate camera travel across chunk and map boundaries.
- Keep collision/picking representation consistent with the visible terrain and update it safely after edits.
- Validate lighting, normals, material response, chunk seams, and camera movement before adding advanced terrain materials.

#### PR 3 (future GitHub PR): `0.05-3-[GitHub PR]-PreAlpha` — Terrain sculpting tool and editor workflow
- Add a dedicated Terrain mode/tool, integrated with the existing Home/no-tool mode and mode-toggle/Escape behavior.
- Provide an in-world brush preview with clear radius and strength indication; preview must not modify terrain.
- Implement controlled raise/lower, flatten-to-target, smooth, and level/grade operations with adjustable brush radius, strength, falloff, and target height where relevant.
- Use stable brush sampling and frame-rate-independent input so results do not depend on frame rate or mouse event frequency.
- Support undo/redo or an equivalent transactional edit history before exposing destructive sculpting as a normal workflow.
- Update only affected terrain chunks and their dependent collision/picking data; preserve chunk boundaries and neighboring samples.
- Keep brush operations deterministic and testable. Define how edits behave at map edges and across multiple chunks.
- Add UI safeguards for active brush state, numeric input focus, cancel/commit, and accidental mode switching.

#### PR 4 (future GitHub PR): `0.05-4-[GitHub PR]-PreAlpha` — Terrain materials and surface painting foundation
- Establish terrain material selection and a small material catalog with stable IDs and resource references.
- Support a controlled initial set of terrain surface types and a blend/paint representation that works across chunk boundaries.
- Ensure albedo, normal, roughness, and any packed maps use correct sRGB/linear import and consistent world scale.
- Add a terrain paint brush only after sculpting and persistence are stable; include radius, strength, falloff, and undo/redo.
- Avoid committing to a large texture-splat system until memory, shader complexity, and asset requirements have been measured.
- Keep terrain surface selection distinct from road and sidewalk profile material selection.

#### PR 5 (future GitHub PR): `0.05-5-[GitHub PR]-PreAlpha` — Road/terrain integration and terrain scalability
- Make road cross-sections interact correctly with terrain: terrain should rise to free road edges or roads should be inset; road ends should terminate smoothly rather than leaving open faces.
- Define how bridges, tunnels, retaining walls, cut/fill, and steep slopes are represented, but implement only the simplest validated road-ground transition in this PR.
- Ensure sidewalk end caps and road curb returns meet terrain without leaks or floating edges.
- Profile terrain-only, road-only, and combined scenes. Establish repeatable frame-time percentiles, CPU process/physics, render counters, memory, and subsystem rebuild timings.
- Benchmark the 16 × 16 km target and establish a measured scalability path toward the 80 × 80 km casual-mode ceiling; test developer-mode dimensions beyond that ceiling separately. Record generation time, active/resident chunk counts, memory, streaming latency, LOD transitions, and edit/save costs—not just FPS in a small loaded scene.
- Replace broad terrain rebuilds with measured dirty chunks/regions. Optimize visibility, batching, instancing, and terrain LOD while preserving close-range quality.
- Keep Texture2DArray, occlusion culling, streaming, virtual texturing, and alternate renderer prototypes conditional on measured evidence.
- Validate idle, sculpting, painting, camera movement, road creation/editing, and terrain/road intersections. Measure profiler overhead enabled/disabled and avoid inclusive parent/child totals.

**0.05 completion gate:** a new city loads with terrain data; terrain is visible and pickable; the user can sculpt and undo edits; chunk seams remain closed; save/reload preserves terrain; roads and sidewalks meet the terrain without obvious floating/leaking edges; basic performance baselines are recorded. No later parcel/building work should depend on a terrain feature that has not passed this gate.

### 0.06 — editor UI visual overhaul and world layout

Goal: deliver the first deliberate visual-design pass for the editor, then build the parcel and zoning workflow on top of the modular architecture from 0.04.

#### PR 1 (future GitHub PR): `0.06-1-[GitHub PR]-PreAlpha` — Editor UI B: visual redesign
- Establish a consistent visual language: typography, spacing, hierarchy, color, iconography, states, and restrained motion/feedback.
- Redesign navigation, toolbars, context panels, profile/material editors, selection properties, menus, dialogs, and inspectors as one coherent interface.
- Improve viewport integration, panel placement/resizing, density, discoverability, and visual feedback without obscuring the world.
- Preserve the shared tool lifecycle, editor services, Rust-owned simulation/profile data, and reusable UI components established in UI A.
- Keep direct in-world editing and precise numeric controls editing the same underlying data.
- Include accessibility, keyboard focus, small-window behavior, contextual help, and readable scaling in the visual system.
- Validate the design in real workflows across Road and Terrain tools, not only static mockups.

#### PR 2 (future GitHub PR): `0.06-2-[GitHub PR]-PreAlpha` — Roadside boundaries and parcel generation
- Define parcel boundaries from road frontage, road intersections, terrain slope, and minimum/maximum parcel dimensions.
- Handle corner parcels, irregular blocks, cul-de-sacs, dead ends, and parcels spanning uneven terrain.
- Preserve stable parcel IDs and deterministic regeneration; edits to one road should invalidate only affected blocks/parcels where practical.
- Define setbacks, frontage, access points, and buildable-area polygons independently from visual building meshes.
- Provide debug visualization and tests for parcel topology and geometry.

#### PR 3 (future GitHub PR): `0.06-3-[GitHub PR]-PreAlpha` — Zoning and land-use data
- Add zoning categories and per-parcel zoning assignments as data, not as a hard-coded building choice.
- Define zoning rules, density/intensity limits, frontage requirements, setbacks, and basic compatibility constraints.
- Add a zoning paint/select tool with a clear preview and undoable operations.
- Keep zoning independent of building generation so the same parcel can later host different building assets or procedural variants.
- Persist zoning and parcel references with stable IDs and migrations.

#### PR 4 (future GitHub PR): `0.06-4-[GitHub PR]-PreAlpha` — Buildable-area and foundation preparation
- Define a terrain-aware buildable footprint and foundation datum for each parcel.
- Reuse the road/sidewalk/curb boundary conventions so future buildings align to the back of sidewalk or the parcel setback, not to arbitrary mesh edges.
- Detect excessive slope and identify when grading, retaining walls, or a different foundation strategy would be required.
- Add placeholder footprint visualization only; do not treat temporary test blocks as the building framework.
- Validate parcels on flat, sloped, irregular, and corner lots.

**0.06 visual target:** the editor receives its first intentional visual-design pass, and the world gains readable parcel/zoning overlays with consistent colors, line weights, selection states, and previews. These are foundational production-facing visuals, not final asset fidelity.

### 0.07 — simulation integrity and city systems

Goal: prepare the simulation layer to use the increasingly complete physical city without allowing simulation work to destabilize editing and saves.

#### PR 1 (future GitHub PR): `0.07-1-[GitHub PR]-PreAlpha` — Citizen/household integrity and world references
- Revisit household consistency once the relevant simulation systems are ready: unique household IDs; all household member IDs reference living citizens; every living citizen's household field agrees with membership; both representations agree in both directions.
- Validate citizen/household references when roads, nodes, parcels, or other world entities are removed or regenerated.
- Keep persistent IDs separate from vector/storage indices throughout simulation, bridge, and save APIs.
- Add deterministic save/load and mutation regression tests.

#### PR 2 (future GitHub PR): `0.07-2-[GitHub PR]-PreAlpha` — Simulation feature re-entry gate
- Reassess the disabled simulation-events system only after the event model, ownership, save format, and lifecycle are explicitly designed.
- Do not silently reactivate old event code; audit it, write a design note, and add tests before implementation.
- Integrate simulation systems with roads, terrain, parcels, and zoning through stable references rather than renderer nodes.
- Keep this PR scoped to foundational simulation correctness; new large simulation features need their own planned PRs.

**0.07 visual target:** simulation entities and debug/inspection views should be legible and visually consistent with the world. Citizen and household presentation can remain simple, but must be intentional and clearly distinguishable from debug-only representations.

### 0.08 — asset library, visual quality, and scale

Goal: improve content fidelity and scale using measured resource budgets rather than global visual simplification.

#### PR 1 (future GitHub PR): `0.08-1-[GitHub PR]-PreAlpha` — Production asset library and residency budgets
- Preserve high visual fidelity through distance/importance-based representation changes rather than global simplification.
- Track texture dimensions, channels, mipmaps, GPU import/compression format, and estimated resident memory for each material family.
- Use shared material instances, reusable material libraries, atlases/trim sheets, instancing, shared geometry, and impostor/cluster representations where appropriate.
- Define resolution tiers by screen-space role; use mipmaps, hardware block compression, and correct sRGB/linear handling.
- Add distance-based mesh/material LOD and residency management. Investigate streaming/virtual texturing only if conventional compressed mipmapped assets and LOD residency prove insufficient.
- Track total video-memory growth as production content scales.
- Compare Godot Forward+ D3D12 and Vulkan under controlled identical scenes before attributing a limitation to the engine; alternate Bevy/wgpu renderer prototypes remain research-only unless evidence justifies them.

#### PR 2 (future GitHub PR): `0.08-2-[GitHub PR]-PreAlpha` — Visual consistency and world polish
- Establish consistent lighting, color-management, material response, road/sidewalk/curb/terrain palette, and distance readability.
- Audit material maps for import color space, channel packing, normal strength, roughness, world scale, and mip behavior.
- Improve terrain and road transition visuals, surface wear readiness, and asset presentation without introducing expensive per-object material duplication.
- Keep interactive render-target road wear/player customization dormant unless a separately scoped feature demonstrates a clear need.

**0.08 visual target:** replace core placeholder presentation with a curated, representative asset/material set; establish lighting, color management, surface response, LOD, and memory budgets. Prioritize close-range quality for roads, sidewalks, terrain, and common world assets.

### 0.09 — city interaction and production workflow

Goal: consolidate the tools and world systems into a coherent city-editing experience before the 0.11 Alpha building milestone.

#### PR 1 (future GitHub PR): `0.09-1-[GitHub PR]-PreAlpha` — Unified build/edit workflow
- Bring Road, Terrain, Parcel, and Zoning tools into a consistent mode/tool framework with Home as the true no-tool state.
- Standardize selection, snapping, preview, cancel/commit, undo/redo, keyboard focus, and debug visibility behavior across tools.
- Ensure all tools share the same terrain-aware picking and stable world-coordinate conventions.
- Keep editor panels responsive at small viewport sizes and ensure text input never triggers global shortcuts.

#### PR 2 (future GitHub PR): `0.09-2-[GitHub PR]-PreAlpha` — World validation and save migration hardening
- Add whole-city validation for roads, intersections, terrain chunks, parcels, zoning, and stable cross-references.
- Provide clear handling for invalid or missing references and versioned migrations for every persisted world subsystem.
- Add representative large-city save/load tests and deterministic regeneration checks.
- Document backup/recovery expectations for development saves.

**0.09 visual target:** unify visual feedback across tools and world interactions: previews, selection, hover, snapping, validation states, and overlays should share a consistent visual language and remain readable at city scale.

### 0.10 — pre-building stabilization

Goal: a deliberate quality and compatibility gate before the first genuine building framework.

#### PR 1 (future GitHub PR): `0.10-1-[GitHub PR]-PreAlpha` — World foundation release candidate
- Run a full audit of road geometry, intersections, one-way and asymmetric roads, curbs, sidewalks, markings, terrain sculpting/painting, parcels, zoning, and terrain-aware picking.
- Close high-impact geometry, save/load, input, and rendering defects; explicitly defer only issues with documented reasons and owners.
- Establish baseline performance and memory budgets for representative city sizes.
- Verify clean startup, editing, undo/redo, save/reload, and recovery from malformed or older saves.
- Freeze foundational data contracts for roads, terrain, parcels, zoning, and stable IDs before building work begins.

**0.10 visual quality gate:** audit the core world presentation for missing/temporary materials, broken lighting, inconsistent scale, unreadable markings, obvious geometry leaks, and placeholder visuals in frequently viewed areas. Record deliberate exceptions for content that belongs to the building milestone.

### 0.11 — Alpha: building framework and complete city presentation

Goal: deliver the first Alpha release. The core city-building loop must work end-to-end, the major world systems must fit together, and the game must present a coherent visual identity. Alpha does not mean every planned simulation or content feature is complete; it means the foundational experience is playable, integrated, stable, and visually intentional.

#### PR 1 (future GitHub PR): `0.11-1-[GitHub PR]-PreAlpha` — Parcel-aware building framework
- Design and implement the real parcel-aware building framework, including asset/procedural building representation, foundation placement on terrain, zoning compatibility, stable building IDs, save/load, and road/sidewalk frontage relationships.
- Support a first usable building placement workflow with validation, preview, commit/cancel, selection, and editing through the shared editor architecture.
- Ensure buildings respect parcel buildable areas, terrain/foundation constraints, setbacks, and zoning rules.
- Temporary test blocks and placeholder meshes do not satisfy this milestone.
- Split the building framework implementation into detailed PR assignments when the 0.10 gate is complete and the parcel/terrain contracts are validated.

#### PR 2 (future GitHub PR): `0.11-2-[GitHub PR]-PreAlpha` — Alpha visual and presentation pass
- Deliver a representative, coherent visual set for the core city: buildings, roads, sidewalks, terrain, street furniture/props where needed, and visible citizens/vehicles appropriate to the implemented systems.
- Establish a consistent environment, lighting, material response, color palette, scale, and camera presentation across the city.
- Replace conspicuous placeholders in the primary build/edit loop. Temporary or simplified representations may remain for low-priority or not-yet-implemented systems, but they must be deliberate and documented.
- Ensure UI B, world overlays, selection/hover/placement previews, and in-world feedback form one coherent presentation.
- Validate both close-up and city-scale readability, including markings, terrain transitions, building placement, and road frontage.
- Set practical performance and memory budgets for representative Alpha cities; preserve quality through shared resources, instancing, and measured LOD rather than indiscriminate visual simplification.

#### PR 3 (future GitHub PR): `0.11-3-[GitHub PR]-Alpha` — Alpha integration, stability, and release gate
- Validate the complete core loop: create/load city, author roads, sculpt terrain, generate/edit parcels, assign zoning, place/edit buildings, and save/reload without losing references or state.
- Resolve high-impact defects in world validation, save migrations, undo/redo, tool lifecycle, picking, geometry, and presentation.
- Confirm representative citizens/vehicles and other implemented simulation elements integrate with the physical city without requiring unfinished advanced simulation systems.
- Verify startup, recovery, deterministic world integrity, and performance/memory budgets on representative city sizes.
- Audit the project for remaining placeholders in core presentation; every retained placeholder must be an intentional scope decision, not an accidental missing asset or unfinished renderer.
- Publish Alpha only when the core city-building loop is functional, integrated, stable, and visually coherent.

**0.11 Alpha acceptance gate**
- A player can create or load a city, build and edit roads, sculpt terrain, work with parcels and zoning, place and edit buildings, and save/reload the result.
- Roads, terrain, parcels, zoning, and buildings use stable references and survive save/load and supported edits.
- The editor has the modular tool architecture from UI A and the first deliberate visual redesign from UI B.
- The core world has coherent lighting, materials, scale, and representative assets; major placeholder visuals are absent from the primary gameplay/building loop.
- Selection, previews, overlays, and tool feedback are readable and consistent.
- No known high-severity defects compromise normal city creation, editing, or persistence; performance and memory budgets are documented and acceptable for representative Alpha cities.

### 0.12 — post-Alpha expansion (scope intentionally open)

Goal: use Alpha feedback and real usage to prioritize the next layer of depth rather than pre-committing to a large feature list before the foundational game is playable.

Candidate areas, to be ranked after the 0.11 Alpha release:
- Deeper citizen, household, employment, business, service, and economic simulation.
- Broader building, vehicle, citizen, prop, and environment asset variety.
- Larger-city performance, streaming, memory, and rendering improvements driven by measured bottlenecks.
- More advanced city workflows and systems that Alpha testing identifies as high-value.
- Additional visual fidelity and polish based on the most visible shortcomings in actual play.

Do not treat these candidates as commitments or Alpha blockers. Promote them into concrete PR assignments after Alpha feedback and project priorities are reviewed.
## Explicitly deferred / not silently folded into another PR

- Simulation events remain disabled intentionally; no implementation PR is assigned until the simulation/event model is reopened.
- Interactive render-target road wear/player customization remains a possible future feature; the current wear-mask path stays dormant.
- Advanced renderer technologies (occlusion, texture arrays, streaming, virtual texturing) and an alternate Bevy/wgpu renderer are experiments only, conditional on profiling evidence.
- Median material selection is deferred until a median cross-section exists. Curb material selection is included when the curb material itself is introduced.
- Full editor redesign is separate from PR 4's focused profile panel workflow.

## Completion and validation policy

- Each PR must list every assigned item and mark it implemented, tested, explicitly deferred with a reason, or still open. No planned item may silently disappear during cleanup.
- Each PR updates `UPDATES.md`; each versioned PR also updates this roadmap and the `save.rs` version comment.
- Static inspection is not a substitute for Godot 4.7.2 runtime validation, Rust compilation/tests, or user visual inspection. Report exactly what was and was not run.
- PR 9 (63) is gated on PRs 6–8 being validated. Do not begin intersections on top of unverified cross-section, marking, curb, sidewalk, or material behavior.

---

# Legacy planning notes and technical reference archive

The material below is retained from the previous planning document to preserve detailed design rationale, measurements, implementation notes, and historical PR context. The active assignments and sequence above are authoritative; historical references are not a second competing roadmap.


This document tracks intended near-term and future work. It is a planning reference, not a statement that these features are already implemented.

## Versioning and release milestones

- GitHub PR numbers are repository-wide and never reset. Starting with the first versioned update, use a second, project-facing release-PR counter that starts at #1 for each version/update.
- In ordinary conversation, identify changes with both numbers: **PR 1 (22)**, **PR 2 (23)**, and so on. The first number is the release-PR number; the number in parentheses is the actual GitHub PR number.
- For the formal/internal release identifier, use **`0.01-1-22-PreAlpha`**: version, release-PR number, GitHub PR number, development stage. The next change in that same update is **`0.01-4-25-PreAlpha`**. Keep the version and stage portions consistent throughout that update.
- When a new version/update begins, reset the release-PR number to #1 while continuing the GitHub PR sequence. For example, a later version's first change might be **PR 1 (24)** with its own formal identifier.
- Use **0.011** for a small patch to 0.01, and **0.02** for the next meaningful update. Treat these as version labels, not decimal quantities.
- PreAlpha is the initial development stage. Progress toward Alpha and Beta as the game becomes more complete; **1.0** is the long-term full-release goal.
- Reserve **0.10** for the first genuine building framework. Reaching it requires the road, terrain, parcel, and zoning foundations to be developed and polished enough to support real buildings. Temporary test blocks or placeholder meshes do not count as the building framework.
- `UPDATES.md` records merged work across both the historical development-PR era and the versioned release-PR era. Each versioned entry should include the ordinary PR notation and the formal identifier, and link to the corresponding GitHub PR.

## Performance and scalability — highest priority
- Treat runtime performance and frame pacing as the top engineering priority across simulation, rendering, editor tooling, and data structures. Establish repeatable Godot runtime profiling before making speculative optimizations.
- Track frame-time distributions (not just average FPS), CPU process/physics cost, rendering counts, memory use, and subsystem rebuild timings in representative scenes. Keep profiler output suitable for comparing baseline and later changes.
- Preserve visual quality while reducing unnecessary per-pixel shader work, texture bandwidth, draw calls, allocations, and rebuilds. Profile before and after each optimization; do not accept a higher average FPS if frame-time tails regress.
- Distinguish wall-clock frame time from aggregate engine callback timings. Report frame-budget overruns and instrument expensive subsystem rebuilds individually.

## Rendering, asset memory, and visual scalability

- Preserve high visual fidelity; performance work must not assume buildings, vehicles, citizens, or roads need to become visually simplistic. Use representation changes by distance and importance rather than globally removing detail.
- Treat texture memory as a budget. Record dimensions, channel format, mipmaps, GPU import/compression format, and estimated resident memory for each production material family.
- Prefer shared material instances and reusable material libraries. Avoid one unique shader/material per object when shared materials with per-instance parameters or compact material IDs are viable.
- Reuse tileable materials, trim sheets, decals, and atlases where appropriate. Consider Texture2DArray for compatible same-sized sets when it improves binding/state changes; arrays reduce material switching but do not inherently reduce texel memory.
- Use hardware-supported GPU block compression, mipmaps, and sensible channel packing. Keep albedo in the correct sRGB path; normal, roughness, metallic, and AO data remain linear. Verify import settings rather than assuming PNG size equals VRAM use.
- Define resolution tiers by asset role and screen-space importance. Reserve very high resolution for close/hero assets; use lower-resolution variants or mip levels for distant/ordinary assets. Do not reduce all assets indiscriminately.
- Plan distance-based material/mesh LOD and residency management so distant districts do not keep every high-resolution asset resident. Investigate texture streaming or virtual texturing only if profiling shows conventional mipmapped, compressed assets and LOD residency are insufficient.
- Use instancing, shared geometry, batching, and impostor/cluster representations for repeated buildings, vehicles, vegetation, and crowds while retaining detailed close-up representations.
- Track texture and total video-memory growth as content scales. The current small-scene texture figure is a baseline, not evidence that hundreds of production materials will fit comfortably.

## Stabilization and foundations

### Editor input and world picking
- Change the Road mode shortcut to **Alt+R**. Road mode is expected to become a sub-tool within a future Build toolbar, so it should not occupy a primary single-key mode shortcut.
- Update all UI labels, help text, and input documentation to advertise Alt+R.
- Replace the camera's flat y=0 ground-plane picking with a terrain-aware raycast that returns the actual terrain surface position. Use one shared picking path for road placement, selection, snapping, and future terrain/build tools.
- Ensure picking behaves correctly at map edges, on steep terrain, and when the ray is nearly parallel to the surface; return no hit when the ray misses the terrain.
- Preserve plain right-click as an editor action. Camera orbit should begin only after a right-button drag crosses a small movement threshold, so a stationary right-click can cancel road creation or clear selection without changing the camera.

### Persistent road ID audit
- Fix `Sim::spawn_civ_at_node` and its callers so road node IDs are resolved through the road ID lookup rather than used as vector indices.
- Audit simulation and bridge code for any remaining assumptions that persistent road node/segment IDs equal dense storage indices.
- Add sparse-ID and post-compaction regression tests for every corrected API boundary.

### Save integrity backlog
- Add household save cross-reference validation when household work resumes: unique household IDs, every member ID alive, each alive citizen's household field agrees with household membership, and both representations agree in both directions.
- Keep this validation planned rather than pulling household work into the current road/editor stabilization effort. Simulation events remain intentionally disabled for now.

### Road-system consolidation
- Treat the current road editor and geometry as work in progress. Consolidate shared curve evaluation, derivatives/tangents, arc length, closest-point queries, splitting, intersection tests, and serialization before adding more curve families.
- Revisit simple drag editing and endpoint behavior; the current quadratic drag is provisional and still needs a better interaction/geometry model.
- Research Cities: Skylines and the Move It! mod before committing to a final curve-editing interaction. The findings and proposed interaction contract are recorded in [ROAD_EDITING_DESIGN.md](ROAD_EDITING_DESIGN.md); keep the simple drag and complex select-then-handle workflows distinct.
- Develop automatic intersections toward a high-quality, Cities: Skylines 2-level system. This is a major subsystem, not a small follow-up to node snapping; it needs explicit intersection geometry, topology, rendering, and robust regression coverage.
- Replace fixed road-type presets with save-owned, editable road profiles. A profile is a saved combination of independent properties (for example width, lane count, travel direction, speed limit, surface, sidewalks, and shoulders); road segments reference a stable profile ID rather than a vector position. Editing a profile updates every segment that uses it.
- Keep the profile's display name and category/type label separate from its actual behavior. The category is UI organization only (for example Small, Medium, Large, Highway); it must never impose lane, speed, width, direction, or material rules. Arbitrary combinations and labels are valid.
- Ship a small set of game-provided default profiles and copy them into a new save. Once a save exists, its profile collection is authoritative and is serialized with that save.
- Future profile portability: when creating or continuing a save, optionally import profiles from another save; optionally export a save's profiles into game-wide persistent profile storage. These are planned features, not part of the initial profile foundation.
- Road profiles, procedural road construction, and road surface texturing/materials are near-term foundations. Keep their data model and rendering pipeline coordinated with road geometry and intersections.
- Long-term, the road editor should become a hybrid of precise text-based controls and direct in-world manipulation, in the spirit of Cities: Skylines 2. Both interfaces must edit the same underlying road/profile data; they must not become separate editing systems. The current prototype UI remains a temporary functional interface until the larger redesign is scheduled.
- Keep complex select-then-edit handles distinct from simple click-and-drag. Both workflows are intended to coexist; neither should silently replace the other.

### General cleanup
- Keep the current editor UI explicitly treated as a prototype. Apply only necessary layout/functional fixes until the planned larger UI redesign is ready; do not mistake these interim controls for the final interface.
- Fix UI/input discrepancies when encountered, including stale shortcut hints and outdated interaction instructions.
- Reconcile `roadmap.md` against the current source without deleting historical reasoning. Mark resolved work as implemented and move intentional deferrals into the appropriate planning sections.

## Road profiles

- Profiles are save-owned records with stable IDs; road segments reference those IDs rather than positions in a profile array.
- Each profile combines independently editable properties. Its name and category are presentation metadata, and the category never dictates lane count, direction, speed, width, or surface.
- Built-in profile templates are copied into new cities. Existing saves keep their own profile collection.
- Future portability: optionally import profiles from another save when creating or continuing a city, and optionally export a city's profiles into game-wide persistent storage.

## Road editing

### Simple edit: click and drag
- Keep the existing direct click-and-drag workflow as the simple editing mode.
- Dragging a road segment reshapes it using a quadratic Bézier curve with one control point.
- The curve should remain stable during continuous dragging and avoid extreme endpoint warping.
- This is the first editing behavior to implement and validate.

### Complex edit: select, then manipulate handles
- A single click selects and highlights a road without moving it.
- Selection reveals invisible-by-default control handles for the road's curve.
- Players drag the handles directly to edit the curve, similar to the existing angle-editing interaction.
- The road remains selected while handles are manipulated; clicking elsewhere or an explicit deselect action clears the selection.
- Simple click-and-drag and complex select-then-edit are separate workflows. Both are intended to coexist.

### Curve types
- Straight segment (no curve data).
- Quadratic Bézier (one editable control point).
- Cubic Bézier (two editable control points).
- Circular arc (separate curve type, editable through a radius handle).

### Circular arc editing
- The arc is defined by its start and end road nodes plus an editable radius handle.
- The straight chord between the endpoints is the reference line for deriving the circle center.
- Moving the radius handle changes both the arc direction (which side of the chord it bends toward) and the radius.
- The road geometry follows only the selected circular arc; it must never become a full circle.
- When selected, optionally draw a subtle dotted full-circle guide to communicate the underlying circle and center.
- Arc sampling, tangents, length, closest-point queries, intersections, splitting, save/load, and rendering must all support the new type before it is considered complete.
- Degenerate or impossible radius configurations need defined handling.

### Future tools
- A dedicated circular-arc creation tool.
- A circle/roundabout tool built from circular geometry.
- A consistent curve-type selector and handle visualization across curve types.

## Historical engineering PR sequence and upcoming release work

The repository-wide PR references below describe completed historical development work. The next game-facing road milestone will be **PR 1 (22)** in ordinary conversation, with formal identifier **`0.01-1-22-PreAlpha`**. Here, 1 is the project release-PR number and 22 is the actual GitHub PR number.

### Completed stabilization and editor-input work

- **PR #14 — Road ID compaction regression-test correction:** keep node 1 connected to a second segment, delete node 0 through the cascading node-delete path, then verify the new node retains ID 3 while occupying vector slot 2.
- **PR #15 — Restore right-click editor actions without losing camera orbit:** stationary right-click cancels road-chain creation or clears selection; right-drag begins camera orbit only after crossing a 6-pixel movement threshold. Shift+right-click remains available for editor actions.

### Road foundations and editing

- **PR #16 — Road editing research and interaction specification:** document Cities: Skylines road construction, Move It! selection/manipulation patterns, City Sim's current editor, and the proposed simple-drag versus complex-handle workflows. See [ROAD_EDITING_DESIGN.md](ROAD_EDITING_DESIGN.md).
- **PR #17 — Road geometry consolidation:** unify curve evaluation, derivatives/tangents, arc-length sampling, closest-point queries, splitting, intersection primitives, and serialization behavior for the existing curve types.
- **PR #19 — Reliable intersections and live preview:** combine intersection reliability with continuous automatic intersections during road dragging. Strengthen detection and graph topology for near-tangent crossings, multiple crossings, endpoint-adjacent intersections, overlapping roads, and nearby intersections; add regression coverage. Provide ghosted preview geometry for proposed splits/connections. Preview and commit must consume the same deterministic intersection result, and invalid or ambiguous results must not partially mutate the graph. Profile continuous recalculation and keep the preview responsive; optimize or constrain its update cadence rather than allowing unstable interaction.
- **PR #20 — Editable road profiles:** replace index-based road types with stable-ID, save-owned profiles; separate the decorative UI category from profile behavior; support lane count, travel direction, width, speed limit, surface, sidewalks, and shoulders; expose profile create/edit/delete and segment assignment APIs; preserve profile references through save/load and road splitting; include legacy save normalization and the endpoint-adjacent intersection test correction.
- **PR #21 — Editor UI viewport/layout fix:** establish a 1920×1080 default viewport/window and keep tall editor panels within the available screen height using scrolling. This is a prototype usability fix, not the planned UI redesign.
- **PR 1 (22) — `0.01-1-22-PreAlpha` — Road rendering and intersection foundations:** implement the agreed cross-section, materials, markings, and initial junction-surface work described below.

### Road surface materials and markings follow-up

- Implement road surfaces as layered, reusable materials rather than unique painted textures per road segment. Keep the base surface (asphalt, concrete, gravel, etc.) separate from overlays and localized detail.
- Use road-aligned, world-scaled ribbon UVs for the main road surfaces: longitudinal coordinates follow centerline distance and lateral coordinates follow the road cross-section. Preserve physical scale across widths and curved sections. Junctions need a dedicated multi-direction mapping solution; the current world-aligned junction patch is provisional.
- Build a reusable Godot shader/material path that blends base color, normal, and roughness maps with optional subtle variation and wear. Keep material definitions keyed by stable IDs and cache shared resources.
- Keep road markings independent from the base surface. Continue using geometry for continuous lane lines and other long linear markings where it gives reliable placement; use decal-style overlays or UV-space mask textures for arrows, stop bars, crosswalks, symbols, and localized paint.
- **Priority before the next proper-intersection implementation — geometry-defined marking overlays:** represent the shape and placement of painted road markings with generated geometry (or geometry-defined UV regions), while a separate shared overlay texture/material supplies only the paint appearance. The texture must not encode the marking's shape. This allows lane-line width, length, dash spacing, taper, arrows, stop bars, crosswalk bars, and other marking layouts to vary independently of the texture asset. Keep the overlay system separate from the asphalt albedo and from the road's structural cross-section; make the geometry follow lane/profile data and road curves. Implement and validate this flexible marking foundation before returning to full topology-aware intersection/junction implementation, so junction markings can later build on it.
- For painted overlays, use a separate grayscale mask/alpha layer (or packed mask atlas) to control where marking color and optional roughness/normal changes appear over the underlying road material. Blend the overlay in the road shader rather than modifying or duplicating the source asphalt texture. Ensure the mask uses a continuous, well-defined coordinate system across road pieces.
- Avoid CPU-side painting or generating a unique combined texture for every road segment as the default approach. Reserve render-target painting for a later interactive road-wear or player-customization feature if it becomes necessary.
- Source initial PBR materials from clearly licensed libraries, record attribution/license metadata, and keep texture resolution, mipmaps, and GPU compression within a defined asset budget.
- Current implementation foundation: shared asphalt and concrete ShaderMaterials use road-aligned ribbon UVs for road strips (U = centerline distance, V = lateral distance). Junction patches temporarily use world X/Z UVs until proper junction mapping is implemented. Each surface supplies albedo, tangent-space normal, and packed ORM maps (R = AO, G = roughness, B = metallic), with procedural grain/detail fallback. Placeholder SVG maps are included and can be replaced by sourced PBR maps without changing the material interface.
- Keep source texture maps shared by material, never duplicated per road or segment. Start at 2048×2048 for close-up use; evaluate 4096×4096 only with real camera-distance tests. Generate mipmaps for all 3D maps and use GPU-compressed imports. Normal maps should use OpenGL (+Y) convention and RGTC-compatible two-channel storage where supported.
- LOD foundation: keep material IDs, world-space mapping, and map sets independent of mesh density. Terrain now has procedural ArrayMesh index LODs; validate transitions and chunk-boundary stitching before expanding their use. Future road rendering should move toward spatially chunked batches with shared materials, then use distance/error-based geometry simplification and reduced distant detail. Texture mipmaps are active texture filtering, not geometry LOD.
- Future optimization pass: the current renderer rebuilds a network-wide mesh on each road revision. Profile this before optimizing; then move to dirty spatial chunks/regions so editing one road does not rebuild the entire network. Keep collision/simulation data separate from visual mesh detail.
- Future — Proper junction formation: replace the current provisional junction surface construction with topology-aware intersection boundaries and robust polygon triangulation. Preserve concave inner corners and road-edge continuity; handle acute angles, unequal approaches, T-junctions, multi-arm junctions, and complex curb/sidewalk transitions. Add corner/miter handling without arbitrarily changing the intended road footprint. The current basic junction result is acceptable as an interim foundation, not the final intersection system.

### Road surface material and texture-scale refinement — PR 18 (39)

- Replace the old scalar UV multiplier with a per-material `texture_world_size` in metres (independent U/V dimensions). The material value describes the real-world footprint represented by one seamless texture tile; it is not tied to image resolution or hard-coded globally.
- Start with 2K source maps for close-up quality. Keep mipmaps enabled and use Godot's GPU-compressed 3D texture import path; the current SVG placeholders remain temporary and can be replaced by 2048×2048 seamless albedo, tangent normal, and ORM maps.
- Use conservative initial physical repeats (4.0 m asphalt, 3.4 m concrete) to avoid conspicuous tight tiling. Adjust each material independently to match the dimensions of the replacement source texture, including non-square maps.
- Remove the broad procedural UV noise that produced visible wavy bands. Keep only very restrained grain as a fallback, with source textures responsible for the actual surface character.
- Re-enable normal-map sampling at low strength so real normal maps are active by default without making the placeholder map overly bumpy. Tune each material separately after visual testing.
- This does not yet solve longitudinal UV phase resets at segment splits or the provisional world-aligned junction mapping. Track those separately; do not claim seam-free continuity until the bridge provides a stable network-space UV phase and junction mapping is reconciled.

### Advanced road editing

- **Future — Simple edit refinement:** revisit quadratic click-and-drag behavior, continuous-drag stability, and endpoint handling while preserving the simple workflow.
- **Future — Complex road selection:** add click-to-select/highlight behavior without moving the road, plus persistent selection and deselection behavior.
- **Future — Complex control editing:** reveal and manipulate curve control handles for selected roads; keep this workflow separate from simple click-and-drag.
- **Future — Circular-arc geometry:** add circular arcs as a first-class curve type across simulation geometry, sampling, tangents, length, closest-point queries, intersections, splitting, serialization, and bridge APIs.
- **Future — Arc and circular-road tools:** add arc handle editing and its optional dotted full-circle guide, then provide dedicated arc and circle/roundabout creation workflows.

### 0.01-PreAlpha road rendering milestone

- Treat total cross-section width as a budget shared by the carriageway, sidewalks, shoulders, and a future median. Support asymmetric layouts in the data model even if the first editor controls are simpler.
- Keep lane count independent from total road width. Divide the allocated carriageway width among the lanes, enforce a configurable modest minimum lane width, and reject or flag impossible combinations rather than silently generating absurdly narrow lanes.
- Clarify and migrate the existing profile `width` semantics if needed: the intended long-term meaning is total cross-section budget, not merely the drivable carriageway width. Make any save-format migration explicit and tested.
- Generate actual road surface, shoulder, and sidewalk geometry from profile dimensions. Preserve curved-road continuity and terrain conformity.
- Use an extensible material catalogue keyed by stable material identifiers. Begin with asphalt and concrete; adding built-in materials should not require changes to road geometry. Keep future player-created materials as a later content-authoring feature.
- Keep markings separate from base surface materials so lane lines can be added and changed without baking them into every road texture.
- Use world-scaled, seamless textures and material parameters designed for future physically based lighting. Avoid per-segment unique high-resolution textures. Texture variation, normal/roughness detail, texture arrays/atlases, and more advanced transitions can be staged as rendering capabilities mature.
- Build junction surfaces from connected road boundaries rather than overlapping road ribbons. Initial target is robust Cities: Skylines 1-level structural fidelity: T-junctions, skewed intersections, unequal widths, multi-road junctions, and material boundaries. Cities: Skylines 2-level quality remains the long-term target.
- Design rendering around optimization without accepting poor visual quality: batch compatible materials, cache resources, avoid unnecessary full-network rebuilds, support dirty-segment/region updates, and separate simulation/collision geometry from visual detail. Use curvature/error-based tessellation as the system matures.
- Do not implement the full lighting system in this milestone. Ensure materials are not dependent on baked lighting and will respond appropriately when real lighting is added.

## Implementation order

1. Consolidate existing straight, quadratic, and cubic road geometry.
2. Build a reliable intersection calculation and graph-topology path, with regression coverage.
3. Use that same result for continuous automatic-intersection ghost previews during road dragging; validate responsiveness and preview/commit consistency.
4. Establish editable save-owned road profiles and their segment references; then build road mesh/material rendering on top of profile geometry.
5. Refine simple click-and-drag editing and endpoint behavior.
6. Add complex select-then-edit selection and curve handles.
7. Add circular-arc geometry throughout the simulation and bridge.
8. Add arc handle rendering/editing and dedicated arc/circle/roundabout tools.

## Scope notes
- Keep the simple drag workflow usable while complex handle editing is developed.
- Do not implement circular arcs as rendering-only geometry; all road geometry operations must agree.
- Preserve stable road and segment IDs through edits and save/load.

## Camera and navigation

### Standard city camera
- Perspective camera starting point: 60-degree vertical FOV, adjustable from 45 to 70 degrees.
- Default view should start above the map at a comfortable elevated city overview (roughly 50–55 degrees downward pitch).
- WASD moves across the ground plane relative to camera yaw; Shift accelerates movement.
- Q/E rotates yaw.
- Right-mouse drag orbits and tilts the camera only after movement exceeds the right-drag threshold; a stationary right-click is reserved for editor actions.
- R/F raises and lowers the camera's orbit focus vertically without changing its pitch; Shift accelerates vertical movement. These camera controls must not conflict with editor-mode shortcuts.
- Shift+right-click is reserved for editor actions (ending a road chain / splitting a segment), avoiding a conflict with camera orbit.
- Middle-mouse drag pans the view in screen-relative ground-plane directions.
- Mouse wheel dollies the camera in/out by scaling orbit distance, with sensible near/far limits and speed scaling.
- Camera movement, pan, orbit, and zoom should remain smooth and frame-rate independent.
- Input bindings should eventually be configurable through a rebindable controls/settings layer.

### Future free camera
- Add an optional free/drone camera mode with full six-axis movement (forward/back, left/right, up/down) and free look.
- Free camera should be distinct from the standard city-builder camera, which remains ground-plane focused and easy to navigate.
- Provide a clear toggle between standard city camera and free camera, with predictable mode-specific controls.


### Texture mapping correction — PR 4 (25)

- The main asphalt/concrete road ribbons use road-aligned UVs: U is distance along the baked centerline and V is lateral distance across the surface, both in world units.
- The shader samples albedo, tangent normal, ORM, and shared detail maps from those UVs. Derive the tangent frame from position/UV derivatives so normal detail rotates with the road.
- Segment splits currently restart the longitudinal UV at the segment start. A later continuity pass should preserve texture phase across split/connected segments using stable network-distance offsets; do not claim global continuity until that is implemented and tested.
- Junction patches temporarily retain world-aligned UVs. Proper multi-arm junction mapping is part of the future topology-aware junction forming work.
- Placeholder SVG maps are development assets, not final art. Replace them with seamless sourced PBR maps while retaining the same filenames/resource slots or updating the material resources accordingly.


### Godot material startup validation follow-up — PR 5 (26)

- Godot 4.7 rejected the normal sampler's `hint_default_normal` modifier. Keep the documented `hint_normal` sampler hint, but do not combine it with an unsupported default-normal hint.
- Startup validation must include shader compilation and material loading before judging road geometry visibility.
- Clean GDScript shadowing/confusable-local warnings encountered in the same startup pass; these are code-quality fixes, not intended behavior changes.
- After this patch, verify straight and curved roads render with both asphalt and concrete materials, then check editor startup warnings independently of shader errors.


### Road material and lighting readability — PR 6 (27)

- Replace the initial high-contrast placeholder albedo speckles with broad, subtle tonal variation and fine low-contrast grain for asphalt and concrete.
- Tune each shared material's albedo, roughness, normal strength, and detail response independently. Avoid increasing normal strength to the point that flat road surfaces appear lumpy.
- The main scene previously had a directional light but no WorldEnvironment or sky resource. Add a procedural sky with restrained ambient contribution and retain a slightly angled directional light for readable surface contrast and shadows.
- Keep terrain explicitly WIP. Only make a modest base-color adjustment for scene readability; do not introduce terrain texturing or terrain shader work in this road-material pass.
- Validate at both city overview and close camera distances. Watch for speckle aliasing, overly dark shadows, washed-out albedo, and terrain/road contrast.


### Terrain and scene-lighting follow-up — PR 7 (28)

- The terrain mesh generator should retain upward-facing normals and triangle winding; verify both whenever terrain topology/export changes.
- Keep the visible sky background independent from the ambient illumination model. Use a predictable neutral ambient fill for the current prototype until a deliberate day/night and sky-driven lighting system is implemented.
- Define the directional key light with an explicit downward-facing orientation rather than relying on an opaque serialized transform. Validate top and underside behavior with two-sided terrain rendering enabled.
- Future day/night lighting must reduce direct and ambient illumination naturally; terrain and road albedo must not remain artificially bright in darkness. Emission should be reserved for actual light sources.

### Terrain rendering and lighting diagnostics
- Investigate the reported black top surface and pale underside using terrain winding, vertex normals, material culling, and light direction as separate variables.
- Keep diagnostic settings reversible: establish a readable baseline first, then reintroduce directional shadows and SSAO independently.
- Verify roadbed height/depth interaction separately; do not mask z-fighting or surface overlap by changing global terrain lighting.


### Terrain and road rendering optimization — PR 9 (30)
- Reuse the existing Rust terrain chunk revision counters from Godot; rebuild only chunks whose revision changes and retain unaffected MeshInstances.
- Supply procedural ArrayMesh LOD index buffers for terrain. Validate distance thresholds and chunk-boundary stitching in Godot 4.7 before increasing LOD aggressiveness; adjacent chunks with independently selected LODs may require edge stitching or skirts.
- Keep terrain double-sided until Godot's actual front-face behavior is visually confirmed against the procedural mesh. Regression tests must assert upward geometric normals and vertex normals, but the final culling mode is a renderer-side validation.
- Keep terrain LOD geometry independent from simulation height data and raycasting.
- Remove high-frequency placeholder shader noise and micro-normal detail that aliases at overview distances. Reintroduce sourced, mipmapped, GPU-compressed PBR maps only after visual and performance comparisons.
- Add measured rebuild timings and rendering statistics. Do not claim an optimization is beneficial until tested on representative city scenes.


### Terrain renderer rebuild — active investigation
- Re-establish a minimal, deterministic terrain rendering baseline before adding terrain textures, advanced lighting, or more LOD complexity.
- Keep Rust authoritative for terrain heights and mesh data, but make the Godot bridge-to-ArrayMesh material assignment explicit and observable.
- Validate material assignment independently from lighting, winding, normals, and LOD selection. A temporary unshaded diagnostic material must visibly affect the generated terrain before it is considered a valid test.
- Confirm the directional light using its basis/rotation, not its world position: Godot DirectionalLight3D ignores position and emits along local -Z. Keep a clear downward-facing key light and moderate energy after the material path is verified.
- Once the baseline works, reintroduce lit terrain, then LODs and terrain texture maps independently. Do not conflate roadbed depth/overlap with terrain illumination.


### Terrain diagnostic correction
- Godot 4 `BaseMaterial3D.SHADING_MODE_UNSHADED` is enum value `0`; value `1` is per-pixel shading. Previous diagnostic scene settings used the wrong enum value, so those tests did not actually bypass lighting.
- Re-run the material/lighting isolation with the correct enum before making further changes to terrain normals, winding, or light setup.


### Terrain lit-rendering isolation — PR 17 (38)
- The corrected unshaded diagnostic confirmed that generated terrain is visible and the configured material reaches its mesh instances. Its uniform green appearance is expected and does not validate lighting or normals.
- The user's test of PR 15 (36) showed that `cull_mode = 0` hides the terrain top and exposes the underside. PR 16 (37) switches to `cull_mode = 1` (front-face culling); the user confirmed the top is now visible but still black.
- Godot's `Environment.AMBIENT_SOURCE_DISABLED` is enum value 1, while `AMBIENT_SOURCE_COLOR` is 2. The scene had `ambient_light_source = 1` despite specifying an ambient color and energy, so those values were ignored. PR 17 (38) changes only the source to 2, activating the already configured color fill. Keep directional light, material, mesh data, normals, and LOD unchanged for this test.
- Rust-side regression tests already assert upward geometric triangle normals and positive-Y vertex normals for the exported terrain. If the lit top surface remains black after this material-only test, add a temporary world-space normal visualization and inspect the actual Godot mesh data before changing the normal-generation algorithm.
- Do not add terrain textures as a workaround for incorrect lighting. Introduce shared, tiling terrain PBR maps only after the lit material baseline is correct; textures change surface appearance, not mesh normals or light response.


## Road surface tiling and rendering performance strategy

### Texture repetition — ranked methods and decisions

1. **Stochastic texturing — first implementation experiment for asphalt.** Start with Mikkelsen-style stochastic hex tiling using the existing seamless asphalt source maps; this contrast-ramp adaptation needs no offline preprocessing or auxiliary texture. It uses three samples per input map, so compare GPU cost and sharpness against the current world-XZ single-sample material. Unity Labs' histogram-preserving stochastic-texture variant is a more involved alternative that preprocesses intermediate textures and uses a lookup table; keep it as a later option if hex tiling does not provide sufficient visual quality. Keep ORM sampling spatially coherent with albedo.
2. **Wang tiles / aperiodic texture atlas — preferred fallback.** Prepare a small compatible set of seamless tiles offline and assemble them non-periodically. This moves complexity into asset preparation and should keep runtime sampling comparatively cheap. Use this if stochastic sampling has unacceptable GPU cost, filtering artifacts, or loss of fine detail.
3. **Macro-scale variation — complementary technique, not a standalone anti-tiling solution.** Add only subtle low-frequency color/roughness variation after the base anti-tiling method is validated. Prefer a small shared variation map or very inexpensive deterministic variation; avoid broad procedural noise that creates visible waves or increases shader cost unnecessarily.
4. **Rotated/offset multi-sampling — defer.** It can disguise repetition but increases texture reads and can produce ghosting or softened detail. Revisit only if the first two methods fail.
5. **Texture bombing — reject for continuous asphalt.** Reserve it for discrete scattered details such as debris or localized wear, where individual fragments make visual sense.

Keep world-XZ projection as the current continuity baseline for isotropic asphalt. Do not assume it is appropriate for directional materials; preserve or restore road-aligned coordinates for surfaces whose grain or pattern has a meaningful direction. The separate geometry-defined road-marking overlay remains independent of all base-surface anti-tiling methods.

### Performance methods — ranked by project relevance

1. **Measure before optimizing — mandatory first step.** Capture Godot 4.7.2 Visual Profiler CPU/GPU frame graphs and the standard script profiler at a fixed viewport size, camera position, and scene state. Record average and tail frame times, GPU time, rendering CPU time, script hotspots, road rebuild timings, draw calls, primitives, and video/texture memory. Distinguish steady-state rendering from edit-triggered rebuild spikes.
2. **Spatial road/terrain chunking — highest architectural priority after profiling.** Replace whole-network road mesh replacement with bounded spatial chunks and dirty-chunk updates. A road edit should rebuild only affected chunks plus neighboring chunks required for continuity. Preserve shared materials and per-chunk frustum culling. Choose chunk size from measured rebuild cost, draw-call overhead, and culling behavior; do not create one node per road segment.
3. **Texture import and bandwidth discipline — high priority.** Audit actual Godot import settings and runtime formats for albedo, normal, and ORM maps. Use supported GPU block compression, correct sRGB treatment for albedo and linear treatment for data maps, packed channels where appropriate, and mipmaps for 3D materials. Mipmaps improve distant sampling/bandwidth but increase resident texture memory, so measure both. Do not infer VRAM usage from PNG file size.
4. **Mesh LOD and hierarchical visibility — high priority as content grows.** Extend the existing terrain LOD direction to roads and future buildings/props. Use distance/error-based mesh LOD for geometry and HLOD/visibility ranges for groups or distant representations. Keep close-range geometry detailed; avoid global simplification.
5. **Material reuse and instancing — foundational policy.** Reuse shader/material resources and shared geometry. Use automatic instancing or MultiMesh for genuinely repeated opaque assets such as props, vehicles, vegetation, and citizens; partition MultiMeshes spatially because their instances are not individually culled.
6. **Occlusion culling — later, scene-dependent.** Evaluate once buildings create meaningful street/building occlusion. It is less compelling in the current open prototype and has CPU/setup costs; combine it with LOD/HLOD only when representative city layouts show sufficient occlusion opportunities.
7. **Texture arrays and atlases — conditional tools, not default memory optimizations.** Use them when compatible material families or measured material/state changes justify them. They can reduce binding/material changes but do not inherently reduce texel memory. Keep GPU compression and residency as separate concerns.
8. **Texture streaming / virtual texturing — defer.** Investigate only if compressed mipmapped assets, resolution tiers, and distance-based residency still exceed measured memory budgets.

### Repeatable profiler capture and log format

- The runtime profiler writes one timestamped JSON Lines file per game session under `user://performance_logs/`; generated captures must remain outside the repository.
- Each session begins with engine/OS/window metadata, then records interval summaries for frame-time percentiles, FPS, frame-budget misses, aggregate process/physics callback costs, rendering counts, memory, and scene object counts.
- Subsystem events (starting with road mesh rebuilds) are written into the same file with named timing fields and geometry counts. Avoid repeated console reports; print only the output path once.
- Capture comparable runs with the same scene, camera, resolution, and interaction sequence. Keep idle, camera movement, selection, stationary drag, moving drag, and road-edit rebuilds as separate test phases. Use the Godot Visual Profiler alongside these CPU/runtime records to distinguish GPU-bound from CPU-bound frames.
- Do not begin broad renderer refactors until captures identify the dominant cost. Prioritize the largest repeatable frame-time contributors and verify each change against the same capture sequence.

### Editor interaction update gating

- During an active road-segment drag, compare the current ground-projected cursor position with the previous frame's position before calling the Rust bridge. If movement is below 0.001 world units, skip the road mutation and selected-highlight mesh rebuild for that frame.
- Keep the existing simple-drag threshold and update continuously while the cursor moves. Apply the same principle to other editor interactions: avoid repeated geometry, bridge, collision, or visual rebuild work when their inputs have not changed.
- Validate with separate profiler captures for selection only, stationary segment drag, moving segment drag, stationary node drag, and moving node drag. Compare frame-time distributions and road rebuild timings under the same camera and scene conditions.
- This is an update-gating optimization, not a replacement for later spatial road chunking. If stationary segment dragging remains expensive, profile the remaining cursor picking/hover path before expanding the fix.

### Planned implementation PRs — minimize fragmentation

- **PR 1 — Road surface anti-tiling and material validation.** Establish a repeatable baseline; implement the stochastic asphalt experiment with an easy comparison against the existing world-space material; verify the offline preprocessing path and shader cost; diagnose asphalt/concrete color through source albedo, import color space, ORM interpretation, and lighting rather than arbitrary tint multipliers. Keep the Wang-tile path documented as the fallback and select the final approach from the user's visual test plus profiler measurements. Do not include unrelated city-wide renderer refactors.
- **PR 2 — City-scale rendering performance foundation.** Use the profiling evidence to implement spatially chunked road updates and appropriate terrain/road visibility or LOD improvements; audit and correct the shared texture import/compression/mipmap policy; retain shared materials and establish measurable memory/rebuild budgets. Add instancing/HLOD for repeated asset families when those assets exist. Keep occlusion culling, texture arrays, streaming, and virtual texturing conditional on measured need.

The PRs should remain coherent and substantial. Do not split each technique into a separate PR. PR 2 may be sequenced after PR 1's baseline and profiling results, but should not begin with speculative optimization before those results exist.

### Validation gates

- Compare the current shader and candidate anti-tiling method at the same viewport resolution, camera distances, lighting, and scene geometry.
- Inspect long straight roads, curves, road splits, junction transitions, and close/overview views. Check albedo repetition, texture sharpness, normal/roughness consistency, and color.
- Record GPU frame time and rendering CPU time before and after. Reject a visual improvement that causes a material frame-time regression at representative camera coverage.
- Test frame-time percentiles and edit-triggered rebuild duration, not average FPS alone.
- Track video/texture memory before and after import changes, including mipmap overhead.
- Preserve the existing road-marking priority: geometry-defined marking overlays must be implemented before the next proper-intersection implementation.


## Road surface anti-tiling — PR 25 (46) experiment

- Test stochastic hex tiling on asphalt using the existing world-XZ projection and current albedo/ORM source maps. The shader uses three randomized samples per map with explicit gradients and shared blend weights for albedo/ORM.
- Keep the feature switchable per material. Asphalt enables the experiment; concrete remains on the original single-sample path as a control.
- No replacement texture or preprocessing asset is required by this hex-tiling implementation. Existing source maps must still be seamless/tileable and stochastic in appearance; replace them only if visual inspection reveals edge seams or directional content incompatible with randomized rotation.
- Compare straight roads, curves, splits, junctions, close views, and overview views. Measure GPU frame time and frame-time percentiles against the same baseline.
- If the six-read path is too expensive or blurs detail, test lower rotation/contrast settings, then evaluate albedo-only stochastic sampling or the planned Wang-tile fallback rather than layering more noise.
- This is an experiment, not a final material approval. User visual and Godot 4.7.2 runtime validation are required.

## Performance audit and implementation — PR 28 (49)

- The first structured profiler capture showed road mesh rebuilds are concentrated during road creation/dragging. The measured average rebuild was approximately 10.4 ms, with bridge geometry extraction accounting for approximately 9.3 ms and mesh construction/assignment accounting for the remainder. Treat this as a measured lead from the captured scene, not a universal cost.
- Keep continuous visual feedback during road editing. Do not throttle or debounce road mesh updates until a measured approach can preserve responsive editing.
- Gate debug-path geometry generation while the overlay is hidden. When the overlay is re-enabled, invalidate its cached road revision so it refreshes once.
- Road-node markers depend on node positions, not every road geometry/profile revision. Compare the returned node buffer before rebuilding the marker MultiMesh or re-querying terrain heights.
- In Select mode, avoid repeating ground raycasts and road hover queries while both the pointer and road revision remain unchanged. During active dragging, process the drag input but skip the separate hover-picking pass.
- Keep these as low-risk update-gating improvements. Verify behavior in Godot 4.7.2 and compare profiler captures with the same interaction sequence.
- Next audit targets should be selected-highlight mesh recreation during drag, road bridge extraction/allocation costs, and the cost of whole-network road mesh replacement. Prioritize by profiler evidence.
- Spatial road chunking/dirty-region rebuilds remain the larger scalability milestone. Do not replace them with per-road-segment nodes or a fixed update throttle.


## Shared subsystem profiler and engine research — PR 30 (51)

**Status: superseded as the runtime profiler/UI direction by 0.03 PR 8.** Retain useful subsystem timing concepts and research, but do not implement the console-spamming rolling/interval profiler as originally described. The replacement is the compact in-game performance HUD and low-overhead telemetry service defined in 0.03 PR 8; detailed traces remain opt-in and developer-only.

**Historical scope (not the current implementation plan)**
- Replace automatic spike-triggered flight recording, rolling history, F10 captures, and F6 markers with a shared interval profiler. Keep timing callsites local to each GDScript and Rust subsystem.
- Instrument per-script callbacks and selected expensive operations. Measure key Godot-to-Rust call wall times separately from Rust internal scopes.
- Aggregate Rust timings per thread and drain them through the GDExtension bridge. Keep scope names attributable to their owning module/function.
- Report call count, total time, average time, and maximum time per scope alongside frame-time percentiles and Godot process/physics/render counters.
- Continue writing JSONL interval logs under user://performance_logs and printing compact summaries to the console.
- Use Godot Visual Profiler for GPU timing; runtime CPU scopes are not GPU timestamps.
- See PERFORMANCE_RESEARCH.md for city-builder rendering precedents, Godot profiler/renderer research, and engine-choice tradeoffs.

**Current direction**
- Keep Godot + Rust GDExtension as the working architecture while diagnosing the rendering regression.
- Compare Godot Forward+ on D3D12 and Vulkan with the same scene, camera, viewport, and workload before considering an engine change.
- Consider a small Bevy/wgpu rendering prototype only if controlled measurements isolate a repeatable Godot engine limitation.
- Choose the next optimization from measurements: road/terrain chunking, dirty-region rebuilds, LOD/HLOD, render-object count, upload volume, or shader/fragment cost.

**Validation gates**
- Verify GDScript parsing, Rust build/tests, bridge sample draining, and stable console/JSONL output.
- Measure profiler overhead with instrumentation enabled and disabled.
- Compare idle, terrain-only, roads-only, terrain+roads, camera movement, selection, stationary/moving segment drag, stationary/moving node drag, and road creation.
- Do not add inclusive parent/child scope totals together. Do not treat CPU draw-submission time as GPU execution time.


## Geometry-defined road markings and surface wear — PR 31 (52)

- Generate marking shapes as a separate batched geometry overlay that follows the authoritative baked road centerline, tangent, cumulative distance, and terrain height. Do not encode line shapes into the asphalt source texture.
- Initial visible marking: one dashed center divider for multi-lane carriageways. Do not emit every internal lane separator in this first pass.
- Keep side/edge lines available as a disabled geometry option. Implement reusable crosswalk-stripe and lane-arrow geometry generators, but do not place them until the intersection system owns explicit crossing/stop-line/turn-lane placement and direction.
- Reuse asphalt albedo and ORM maps for painted overlays through a paint-specific shader branch. Start with a restrained muted yellow center divider; later marking categories can use white or yellow tint variants. Avoid a separate paint texture set unless a future marking requires unique authored detail.
- Keep stochastic anti-tiling on isotropic asphalt. Directional brushed concrete must use road-aligned metric UVs with stochastic rotation disabled; tune its 2 m × 2 m repeat scale and orientation independently.
- Adjust concrete toward a lighter, more neutral grey using material response parameters; preserve the source maps so visual tuning remains reversible.
- Keep a shared dormant wear-mask path for future cracks, patches, and edge damage. Damage must remain a surface cosmetic layer, not road topology or destructive source-texture edits.
- Proper intersection work follows this marking foundation and is responsible for activating crosswalks, stop bars, lane arrows, and junction-specific markings.


## Road markings, vehicle-lane visualization, and curb detail — PR 32 (53)

- Disable technical lane/sidewalk debug overlays by default; retain the P toggle.
- Keep citizen routing on sidewalks. Lane centerlines are a separate vehicle-lane representation and must not change the pedestrian route sampler.
- Make marking styles profile-configurable: side lines and lane dividers default to white, center separation defaults to yellow; each supports solid, double-solid, or dashed styles, with color and width controls. Side lines also expose edge inset.
- Multi-lane profiles generate white dashed dividers between same-direction lanes and preserve center separation.
- Add subdued grey placeholder vehicle blocks along lane centerlines as a temporary visualization of future traffic.
- Paint retains strong white/yellow pigment while reusing asphalt surface and normal detail; audit material toggles and restore valid normal maps and anti-tiling settings.
- Investigate road-surface normal variation and a true curb elevation profile; expose curb dimensions/height in profiler metrics.


## Version 0.02 — road cross-section and one-way foundation

**PR 1 (55): `0.02-1-55-PreAlpha`**

- Replace one total lane count with independent left/right lane counts, preserving legacy save compatibility. Segment A-to-B remains the permanent orientation reference: looking toward B, left and right retain their standard meanings.
- Use US right-hand traffic. A-to-B vehicles occupy the right side; B-to-A vehicles occupy the left. Either side may have zero lanes, enabling one-way roads with one or multiple lanes. A flip action swaps the active direction and left/right roadside configuration.
- Build lane geometry and debug paths independently per side. Derive one-way arrows from the stored segment orientation and show them only while Road mode or debug paths are visible.
- Allow one sidewalk and shoulder per side, independently optional. Pedestrian route sampling uses the preferred traffic-side sidewalk and falls back to the opposite side if that is the only sidewalk present.
- Make center markings and same-direction lane dividers profile-configurable: none, dashed, solid, or solid double; white or yellow. Keep edge lines solid with an independently selectable white/yellow color.
- Add profile controls for curb width/height and generate actual raised curb geometry. Keep the cross-section modular so future road surfaces can extend beyond the current ribbon layout.
- Sidewalk expansion joints are intentionally disabled in the current renderer. Reintroduce them later using a dedicated joint texture or authored geometry, with their own visual tuning and validation.
- Remove temporary ghost-car blocks and hide yellow road-node markers outside Road mode and debug-path mode.
- Refine paint integration with asphalt texture grain/roughness and lighten the concrete response toward the attached light poured-concrete reference.

**Validation gates**
- Run `cargo verify` and the Rust road-profile regression tests.
- In Godot 4.7.2, verify legacy save loading, 1/2/3-lane one-way profiles, both travel directions, asymmetric two-way roads, one-sided/no sidewalks, curb dimensions, sidewalk surface orientation/scale, each marking style/color, and editor/debug-only arrows and nodes.
- Compare close and overview visuals for asphalt paint integration and concrete sidewalk color. Check mesh winding, curb normals, and the transition where sidewalks/curbs meet junction patches.

**Next milestone — baseline lighting and material calibration**
- Establish consistent daylight, environment fill, exposure, and tone mapping before judging road material brightness or moving into broad visual polish. Proper intersections remain planned as PR 13 (68), after the lighting foundation and current cross-section validation. Intersections must own junction geometry, curb returns, crosswalks, stop bars, turn arrows, and lane continuity; segment-end marking clearances remain provisional until then.


## Editor modes, input, and road visual backlog — post-0.02 stabilization

### Immediate mode-state behavior
- Introduce a true **Home / no-tool** state. Home is the default on startup; it is not Select mode and must not display the Select context panel.
- Escape returns to Home when the active tool has no unfinished operation or selection. Preserve a sensible first Escape action when something is active: clear a Select selection or cancel an in-progress road chain/curve; a subsequent Escape returns Home.
- Mode shortcuts are toggles: Alt+R closes Road to Home when already in Road; V closes Select; B closes Destruction; T should close Terrain when it eventually exists. Selecting a different mode still switches directly.
- Editable text controls own keyboard input. While a LineEdit/TextEdit (including SpinBox text entry) has focus, editor-mode shortcuts and camera WASD must not fire.
- Node markers are visible in Road and Select modes, hidden in Home, and visible whenever debug paths are enabled. Do not implement node radius scaling, fading, or dithering yet.
- Road hover/creation ghosts and other tool previews must be hidden in Home. The explicit debug-path toggle overrides Home invisibility for debug overlays.
- Keep one-way direction arrows restricted to Road mode or debug visibility; do not add them to ordinary Select mode.

### Deferred node-visual quality work
- Add a configurable node render radius (independent of picking radius). Investigate distance/cursor-aware shrinking, fading, or dithering as a visual culling technique; retain the user's preferred subtle appearance and avoid implementing this before a dedicated visual test.

### Road geometry and cross-section follow-up
- PR 62 replaces the narrow 4.5 cm chamfer with a continuous ramp spanning the full configured curb width; default dimensions target a 45-degree road-to-sidewalk transition. Verify the visible slope in Godot rather than assuming the generated mesh is correct.
- Sidewalk tops share the exact concrete ShaderMaterial and source maps used by curb/shoulder concrete. The current 2 m × 2 m brushed concrete uses road-aligned metric UVs with no stochastic rotation; sidewalk brush strokes run transversely across the walking direction, while curb/shoulder strokes follow the road.
- Keep vertical sidewalk end caps untextured/solid to avoid degenerate world-XZ texture projection; these are separate from the visible sloped curb transition.
- Add a separate, untextured, near-vertical 90-degree sidewalk end-cap/anti-leak wall around exposed sidewalk ends. It must close the currently floating far-side sidewalk edge and provide a stable future building-foundation alignment edge. Keep this separate from the visible textured curb.
- Future terrain integration: free road edges should blend with terrain (terrain rises to the road or the road is inset); road ends should eventually terminate smoothly. Coordinate this with the terrain-aware cross-section rather than adding permanent crude end walls.
- Keep sidewalk expansion joints removed for now. Later, reintroduce them as a distinct authored feature using a dedicated joint texture or custom geometry, after the base concrete material and UV orientation are validated.
- Sidewalk tops share the exact concrete ShaderMaterial resource used by curb/shoulder concrete. Keep the top as a separate geometry batch, but do not maintain a separate sidewalk texture/material set; replacing the concrete source maps updates both. Directional concrete uses road-aligned 2 m × 2 m metric UVs; sidewalk brush strokes run across sidewalk width and curb/shoulder strokes run along the road. Expansion-joint geometry is currently absent; vertical end caps remain solid neutral.
- Continue checking sidewalk brightness against the source albedo and lighting. The current concrete tuning uses a neutral albedo lift; treat it as provisional until the high-priority baseline lighting/material-calibration milestone (PR 12/67) is complete. The shared concrete material keeps normal mapping and AO disabled while those map conventions are audited.
- Replace the current straight curb ramp with a configurable circular/quarter-round curb profile in a later geometry pass. Define the arc in cross-section space and sweep it along the road frame; keep curb radius, height, and width explicit rather than approximating the curve with a texture or a single flat chamfer.
- One-way roads must always receive the appropriate outer sideline. Add regression/visual coverage for both A-to-B and B-to-A configurations and for 1+ lane one-way roads.

### Road material selection and appearance
- Increase lane/center/edge marking visibility. Diagnose why current white/yellow paint remains muted; compare pigment, asphalt blend weight, roughness/normal contribution, and lighting at close and overview distances. Retain asphalt surface integration rather than making paint look like a flat decal.
- Split profile material selection into at least **road surface** and **sidewalk surface**. Each should be selected independently from the materials actually available in the asset/material library (currently asphalt and concrete); populate dropdowns dynamically from available material definitions rather than hardcoding a list.
- Plan independent median and curb material slots when those cross-section components are introduced. Do not add empty/nonfunctional selectors prematurely.
- Keep material IDs/resource references stable and validate missing-material fallback behavior.

### Road profile editor workflow and safety
- Put the road-profile creation/editor controls behind a collapsible section available only in Road tools. Keep the profile editor scrollable within the available viewport and avoid allowing profile editing controls to obscure/block the active road tool.
- Add an explicit save choice when changing a profile: **update this profile/type** (affects every road segment referencing it) or **create a duplicate profile** (preserves existing assignments). Explain the scope before committing; never silently change all roads when the user expects a one-off edit.
- Preserve profile IDs and segment references when duplicating, updating, deleting, and saving/loading. Add regression tests for each choice and for profile assignment to selected roads.

### Input/UI defects
- Ensure text boxes, including SpinBox editors and future search/name fields, suppress all global mode shortcuts and camera WASD while focused. Verify focus release restores shortcuts.
- Keep the road-profile editor within viewport bounds using its own scroll container and collapsed-by-default section. Verify small window sizes and long profile lists.
- Audit Road mode panel interactions so opening/editing profiles does not prevent placing roads once the profile section is collapsed.

### Required catch-up validation / no silent deferrals
- Before calling the 0.02 road/editor work complete, check every item in this section against implementation and user testing. Mark each as implemented, explicitly deferred with a reason, or still open; do not let an item disappear during PR cleanup.
- Validate one-way edge markings, curb/end-cap geometry, sidewalk UV orientation/scale and shoulder layout, sidewalk material brightness, material dropdown population, profile duplicate-vs-update behavior, text-field keyboard focus, Home/mode toggle/Escape behavior, node visibility, and hover/debug ghost visibility in Godot 4.7.2.
- Record visual issues that require a later asset/material pass as explicit deferrals with the exact dependency/reason. Proper intersections remain a separate next milestone and must consume the validated road cross-section, curb returns, materials, and marking data.


## Directional SunField shadow system — PR 13 (83) onward

The selected alternative to relying exclusively on built-in PSSM is a Rust-owned height-field sun-shadow representation, with Godot retaining texture/resource ownership and GPU shading. PSSM remains available as a fallback and matched performance baseline until the replacement is validated.

### PR 13 (83) — CPU algorithm foundation
**Status: merged, intentionally unvalidated.** The current sweep remains an experimental baseline; its diagonal disagreement warning is unresolved. Do not integrate it into Godot or treat its performance as accepted.
- Add a renderer-independent directional sweep that builds a shadow-ceiling field from a sampled height field.
- Keep the sweep's dependency axis contiguous in memory and export a conventional row-major result.
- Validate against an independent ray-march reference on deterministic and randomized scenes before treating the approximation as correct.
- Do not alter production lighting or existing PSSM settings.

### PR 14 (84) — continuous-sun architecture and benchmark supplement

Before adding world data, threading, rings, or GPU upload, determine how the field responds to a continuously changing sun. Geometry edits and sun motion are separate invalidation dimensions: static geometry does not need to be re-rasterized when the sun moves, but its directional visibility solution does need to change.

**Candidates to compare**
1. **Azimuth-binned horizon field (CPU precompute, GPU evaluate).** For each cell, store the horizon/elevation obstruction for a small set of azimuth directions. At runtime, evaluate the current sun elevation continuously and interpolate/select adjacent azimuth slices. Test angular interpolation for light leaks, over-shadowing, and moving boundary distortion. This is a promising cache for static terrain, not an assumed final solution.
2. **GPU current-direction field.** Keep a height/occlusion texture resident and evaluate the current sun direction on the GPU. Benchmark compute/ray-march variants on the target RX 580. This avoids CPU-to-GPU full-field uploads each sun step but may trade that cost for GPU bandwidth and dependency/dispatch complexity.
3. **Hybrid PSSM + SunField.** Retain Godot PSSM for near-field, dynamic, and complex mesh casters; use a coarse SunField/horizon representation for distant terrain and broad static occlusion. This is the control candidate, not a commitment to a permanent split until visual and performance tests support it.

**Benchmark matrix**
- World extents: 512 m, 2 km, 16 km, and 80 km.
- Resolution sweeps: hold cell size constant while extent grows, then hold sample count constant while extent grows. Record the implied cell size in the latter case.
- Use both a flat receiver-only plane and repeatable caster layouts (isolated pillars, long walls, clustered buildings, and sparse canopy-like occluders). A giant flat plane tests receiver coverage/rendering but does not exercise occlusion accuracy or SunField work by itself.
- Keep camera, viewport, render resolution, material, exposure, sun elevation, and caster arrangement fixed for comparable runs. Record plane extent separately from sampled field dimensions.
- Sun motion: slow continuous sweep, accelerated day cycle, and fixed-angle controls. Measure at several update rates (e.g. 10, 30, and 60 directional updates/s) without silently throttling the rendered sun transform.
- Measure cold build/precompute time, per-angle update time, memory per representation, bytes uploaded, GPU frame time, CPU frame/process time, frame-time percentiles, and visual error. Report CPU and GPU timings separately.
- Validate all directional approximations against an independent ray-march reference over cardinal, diagonal, shallow-elevation, high-elevation, edge-of-field, and randomized scenes. Report false-lit and false-shadow rates separately, plus boundary displacement; do not collapse everything into one disagreement percentage.

**Scaling guardrails**
- The current roadmap baseline is 512 m × 512 m at 2 m/cell (256² samples). At 2 m/cell, 16 km implies 8,000² samples and 80 km implies 40,000² samples. One f32 array would be about 256 MB and 6.4 GB respectively, before work buffers or additional layers. Do not benchmark an 80 km full-resolution field by accidentally allocating it as one dense array.
- Separate large-plane GPU tests from dense CPU-field tests. For city-scale fields, test tiled/ring windows and multi-resolution summaries only after a single-window algorithm has correctness and scaling evidence.
- A fixed 512² sample count over a larger plane is a lower-detail test, not a higher-scale equivalent. Always report world-space cell size.
- Preserve PSSM as the current production baseline until the complete alternative demonstrates acceptable visual quality and end-to-end performance on target hardware.

**PR 14 non-goals**
- No change to production lighting, PSSM settings, terrain generation, or terrain plane size.
- No Rust algorithm rewrite until the independent reference harness identifies the current recurrence's failure modes.
- No worker thread, incremental geometry invalidation, camera-centered rings, Godot texture upload, or dynamic-object integration.
- No claim that external prototype timings transfer to this repository or the RX 580.
 
### PR 15 (85): `0.03-15-85-PreAlpha` — Hybrid PSSM + SunField rendering
**Status: merged.** This PR established the implementation scope and validation gates; renderer code is delivered in PR 16 (87) and follow-on implementation work. PR 14's benchmark run was reported clean by the project owner, with behavior comparable to the preceding baseline. The run did not include the previously discussed performance-HUD layout corrections. Exact benchmark values should be recorded from the run artifacts when available; do not invent timings or infer a measured win.

**Goal**
Implement one integrated hybrid shadow path rather than another research-only milestone. Preserve the current Godot PSSM renderer as the detailed near-field and complex-geometry solution while introducing SunField for terrain-scale/static heightfield occlusion. Both representations must follow the same continuously moving sun.

**Implementation sequence**
1. Establish correctness gates for the existing Rust SunField against an independent ray-march reference. Cover cardinal/diagonal azimuths, shallow/high elevations, field boundaries, randomized heightfields, and report false-lit/false-shadow rates separately. Fix the diagonal recurrence before trusting its output.
2. Build deterministic benchmark content: large receiver planes plus repeatable pillars, walls, building clusters, and canopy-like test casters. Keep receiver coverage tests separate from heightfield occlusion correctness. Include large world extents without allocating unbounded dense fields.
3. Implement a terrain-heightfield input path and bounded SunField representation. Keep world-space cell size explicit; do not silently equate plane dimensions with field dimensions. Select the continuous-sun representation using the clean PR 14 benchmark evidence, then validate the chosen update path over a full sun sweep.
4. Integrate SunField into Godot as a secondary broad/static shadow contribution while retaining PSSM for detailed, dynamic, and complex mesh casters. Define a stable overlap/blend contract to prevent double-darkening, false-lit seams, and hard transitions. Long low-angle shadows must not be incorrectly discarded solely because their caster is nearby or far away.
5. Keep Rust computation off the render-critical path where practical, but do not move simulation ticking as part of this work. Godot resource mutation and GPU texture upload remain on the main thread. Bound per-frame upload work and retain the last valid field if a rebuild fails or becomes stale.
6. Add debug visualization/toggles for PSSM-only, SunField-only, and combined output, plus field bounds/resolution and update diagnostics. Keep the production fallback to PSSM available.
7. Correct the performance HUD layout alongside the renderer work: keep FPS/frame-time metrics visible, prevent clipping at constrained viewport sizes, and avoid overlapping the editor toolbar/tools. Preserve the F3 toggle and existing metrics; verify the HUD remains present after scene/UI changes.
8. Compare hybrid against PSSM-only under identical camera, viewport, sun, receiver, and caster conditions. Record CPU build/update time, upload bytes/time, GPU/frame time, frame percentiles, memory, and visual error on target hardware. No performance improvement is claimed until these measurements are recorded.

**Architecture constraints**
- Rust owns deterministic heightfield/derived field computation; Godot owns textures, materials, scene resources, and presentation.
- PSSM remains the reliable detailed-shadow path and fallback throughout this PR.
- A single-height XZ field is not a general representation of overhangs, bridges, arches, layered buildings, or arbitrary mesh casters. Keep those on PSSM; do not pretend the coarse field replaces them.
- Sun direction/elevation stays visually continuous. Shadow-field update cadence may be decoupled only if temporal error is measured and bounded.
- No simulation tick/threading redesign, no wholesale renderer rewrite, and no unbounded full-world dense allocation.

**Validation gate**
- Rust correctness tests agree with an independent reference within explicit thresholds, including diagonal cases.
- Godot 4.7.2 loads the scene and extension; PSSM-only fallback remains functional.
- SunField and combined modes are visually checked through a full sun cycle, camera movement, and field-boundary crossings.
- HUD/FPS panel remains visible and unclipped at default and constrained viewport sizes, without covering essential editor controls.
- Target-hardware comparison records visual quality and CPU/GPU/upload/memory costs separately.

### PR 16 (87): `0.03-16-87-PreAlpha` — Hybrid SunField terrain integration
**Status: implementation in progress.**

- Expose a Rust bridge snapshot builder that converts terrain heights into world-space SunField input and rasterizes current site/building footprints as 3 m × 6 m occluders.
- Add a terrain spatial shader that samples the SunField ceiling texture and blends its broad terrain contribution in beyond the near PSSM region. PSSM remains enabled for close terrain and all other scene geometry.
- Add a graphics-panel toggle and status readout, plus a deterministic 15-caster benchmark layout for repeatable visual checks.
- Update the performance HUD to remain inside constrained viewports and scroll its metrics rather than clipping.
- CPU sweep now runs on a dedicated Rust worker using owned snapshots; Godot polls completed results and performs Image/ImageTexture creation and upload on the main thread. Only one request is outstanding; results are rejected if the request ID, world revisions, or sun direction are stale, and the previous valid texture remains active while work is pending or fails.
- Snapshot extraction and terrain/site rasterization still occur on the main thread. Incremental invalidation, multi-resolution rings, and a bounded/partial texture upload strategy remain outstanding.
- Current field representation includes terrain, site footprints, session-only box casters, and sampled road-surface vertices. Road points are currently stamped at terrain-grid resolution rather than triangle-rasterized. Trees, arbitrary production meshes, overhangs, and layered geometry remain outside the heightfield representation and require a layered/mesh fallback.

**Remaining implementation gates**
1. Independent Rust ray-march comparison and diagonal/shallow-angle accuracy report for the actual tuned recurrence.
2. Move terrain/site snapshot extraction off the main thread only if profiling shows it is material; keep simulation ownership safe and never expose live Sim references to the worker.
3. Add incremental terrain/building invalidation and multi-resolution rings with explicit memory budgets.
4. Validate shader PBR/ambient response and hybrid transition on RX 580; test full sun cycle, camera movement, and large-plane/caster cases.
5. Record matched PSSM-only vs hybrid CPU/GPU/upload/memory/frame percentile results. No performance win is claimed.

### Subsequent implementation gates
1. **Soft shadows and hybrid exceptions:** evaluate penumbra approximations and a limited shadow-map path for geometry that does not fit the height-field model.
2. **Production decision:** compare visual quality, CPU/GPU frame time, upload cost, memory, and invalidation behavior against matched PSSM captures. Keep PSSM as fallback unless the complete path wins.

### Explicit constraints
- Rust owns sampled shadow input and derived CPU field data; Godot owns rendering resources and GPU uploads.
- SunField is derived render data, not simulation truth and not save data.
- No simulation-thread migration is bundled into shadow work.
- A single height per XZ cell is not a general 3D occlusion representation. Elevated roads, overhangs, tree canopies, and similar cases need a separate representation or shadow-map fallback.
- Do not infer RX 580 upload/GPU performance from CPU-only benchmarks.


### PR #88 — SunField caster integration and PSSM calibration

- Replace the generic directional-shadow control with a PSSM toggle and fixed two-split settings; remove cascade tuning sliders.
- Make SunField-only mode bypass the near-camera blend fade, while combined mode transitions from PSSM to SunField across a fixed overlap band.
- Feed benchmark/placed box casters and sampled road surface geometry into the Rust height snapshot; rebuild when those external caster inputs change.
- Validate terrain appearance, road and cube occlusion, transition continuity, worker invalidation, and actual GPU upload/runtime behavior before considering this production-ready.


### PR #89 — Terrain PBR restoration and SunField diagnostics

- Preserve Godot's standard spatial PBR lighting for terrain; do not replace it with a custom light function merely to apply SunField visibility.
- Apply broad SunField visibility in the terrain material while retaining PSSM for near-field/dynamic/complex shadows and the existing distance blend.
- Report shadowed-cell count, percentage, and maximum shadow depth from the completed Rust field. A texture marked active is not sufficient evidence of meaningful occlusion.
- Include the external caster revision in worker results and reject results built from obsolete road/debug-caster snapshots.
- Validate with PSSM disabled and SunField enabled using deterministic benchmark casters; confirm terrain appearance, shadow direction, field bounds, and combined-mode transition in Godot 4.7.2. Then compare PSSM-only and hybrid output on the target RX 580.


### PR #90 — SunField quality: resolution, accurate footprints, and boundary reconstruction

**Status: planned implementation.**

Target operating range is approximately 100 m through 500 m–1 km, before terrain imposters take over. The field must retain credible caster dimensions, shadow direction/length, and stable boundaries across this range.

1. Decouple SunField sampling resolution from the terrain mesh grid. Evaluate independent 1 m and 0.5 m grids with explicit bounds and memory budgets; do not assume the finest setting is the default until target-GPU upload cost is measured.
2. Correct caster coverage. Replace broad floor/ceil stamping with cell-footprint-aware rasterization for box casters and building/site footprints. Preserve sub-cell placement and avoid inflating small objects.
3. Validate the directional sweep against an independent geometric/ray-march reference at cardinal, diagonal, shallow, and high sun elevations. Separate errors from input rasterization, sweep recurrence, and shader sampling.
4. Prototype boundary reconstruction as a distinct optional stage. Compare raw field, geometry-aware smoothing, and contour/polygon reconstruction from the shadow mask. Reconstruction must not alter the underlying occlusion data or expand shadow footprints.
5. Keep the shader cost bounded. Prefer a compact representation and local per-cell/contour processing over per-pixel iteration through a large polygon list. Evaluate GPU upload, memory, worker time, and fragment cost separately.
6. Validate on deterministic casters at the intended 100 m–1 km range, including the PSSM transition and handoff to terrain imposters.

**Acceptance criteria**
- Measured shadow footprint agrees with geometric reference within a documented tolerance at tested sun angles.
- Small casters do not gain a systematic one-cell border or inflated footprint.
- Resolution and reconstruction modes can be toggled independently for A/B captures.
- No visible discontinuity or double-darkening across the PSSM overlap.
- CPU generation, upload bytes/time, GPU frame cost, memory, and visual error are recorded independently on target hardware.

**Constraints**
- PSSM remains the near-field and complex-geometry path.
- SunField remains a terrain/distant-heightfield representation; it does not become a general solution for overhangs or layered geometry.
- No assumption that polygon conversion is cheaper or inherently more accurate. It is an experiment to compare against filtered raster output.
- No save schema changes are intended; SunField remains derived render data.


### PR 21 (92): `0.03-21-92-PreAlpha` — SunField contour reconstruction and leakage correction
**Status: merged.**

The merged PR #91 improved the sampling grid and introduced linear reconstruction, but the supplied comparison still shows pixelated PSSM edges and a smoother SunField result with apparent footprint leakage. This follow-up isolates the geometric boundary and receiver-coverage problems instead of tuning darkness.

**Implementation sequence**
1. Reproduce the supplied cube comparison with matched sun direction/elevation, caster dimensions, receiver plane, and camera. Record the expected projected footprint analytically.
2. Instrument and test each stage independently: caster rasterization, SunField sweep recurrence/interpolation, exported ceiling values, texture sampling, receiver-height threshold, and PSSM/SunField overlap.
3. Correct the source of leakage without globally shrinking valid shadows or masking errors with a larger threshold. Add regression cases for self-shadowing, edge-adjacent receivers, sub-cell caster placement, cardinal/diagonal sun, and multiple/disconnected shadows.
4. Add contour extraction with sub-cell edge interpolation and straight-segment stitching. Triangulate closed shadow regions for an optional vector presentation path; retain raw raster and filtered raster modes for identical-input A/B comparison.
5. Validate area, centroid, and boundary deviation against an independent geometric projection/ray reference. Do not allow polygon simplification or raster reconstruction to dilate the source footprint.
6. Preserve current PSSM settings and transition. Compare footprint first; leave the PSSM-vs-SunField darkness mismatch for separate material calibration.

**Acceptance criteria**
- No shadow appears on receiver points outside the independently computed projected footprint, within a documented sub-cell tolerance.
- No self-shadowing or false positive shadowing on flat receiver surfaces.
- Polygon output has no cracks, unintended filled holes, or footprint expansion; disconnected regions remain disconnected.
- Raw raster, filtered raster, and vector polygon modes are independently selectable for A/B testing.
- Cargo tests/build and Godot 4.7.2 parse/runtime are recorded; no unrun target-GPU performance claims.


### PR 22 (93): `0.03-22-93-PreAlpha` — SunField vector boundary implementation
**Status: merged.**

**Implemented foundation**
- Added marching-squares contour segment extraction from `ceiling - sampled_height` with interpolated crossings in world coordinates.
- Contour extraction is read-only and does not change the underlying shadow field.
- Added unit tests for sub-cell interpolation, world origin/cell size, immutability, and invalid thresholds.

**Remaining implementation**
1. Stitch segments into closed loops with deterministic handling of saddle cells, disconnected regions, and holes.
2. Validate contours against analytic projected-caster footprints and add edge-leakage regressions.
3. Add polygon triangulation and Godot rendering as an optional presentation mode; preserve raster A/B modes.
4. Identify and correct the source of apparent leakage across sweep propagation, texture filtering, receiver-height mismatch, and PSSM blending.
5. Validate on the supplied cube scene and target hardware. Do not claim runtime or performance results until run.


### PR 23 (94): `0.03-23-94-PreAlpha` — SunField vector rendering and organic caster support
**Status: draft / implementation in progress.**

**Implemented foundation**
- SunField worker now exports interpolated contour segments alongside the ceiling texture data.
- Godot stitches shared endpoints into closed loops, triangulates simple loops, and renders an optional vector overlay; the graphics panel exposes an A/B toggle that disables raster SunField shading while vector mode is active.
- Debug caster records now carry shape metadata. Ellipsoids contribute an elliptical footprint and analytic upper-ellipsoid height rather than their square AABB.
- Deterministic benchmark layout includes round and elongated ellipsoid casters.

**Remaining work and validation gates**
1. Validate contour stitching at ambiguous vertices, nested loops/holes, disconnected components, and field boundaries; simple-loop triangulation must not silently fill holes.
2. Add analytic projected-footprint and leakage regressions for boxes and ellipsoids, including sub-cell offsets and diagonal sun directions.
3. Diagnose and correct leakage without widening, shrinking, or globally blurring the valid footprint.
4. Run Cargo tests/build, Godot 4.7.2 parse/runtime, visual A/B at 100m/200m/500m, and target RX 580 profiling where available. No runtime or performance result is claimed until run.


### PR 24 (95): `0.03-24-95-PreAlpha` — Make SunField vector contours visible
**Status: merged; ribbon renderer superseded by PR #96.**

- Raster SunField remains enabled in vector mode; vector geometry is an additive overlay. The previous closed-loop-only fill path was replaced with independent segment ribbons so open contours are not discarded.
- Render every marching-squares segment as a narrow world-space ribbon. This removes the closed-loop requirement that previously discarded open contours and field-edge intersections.
- Report supplied segment count and generated triangle count in runtime diagnostics.
- Keep vector extraction independent from raster texture filtering. Confirm contour threshold against the raster's 0.015–0.075m transition.
- Validate visible alignment and leakage on boxes, spheres, ellipsoids, and clustered organic casters.


### PR 25 (96): `0.03-25-96-PreAlpha` — Filled SunField shadow polygons
**Status: superseded by PR #104.**

- Replace contour strokes with a filled mesh derived from the raw shadow-depth scalar field.
- Split each grid cell into four triangles around its bilinear-average center and clip each triangle against the shadow threshold. Shared grid-edge crossings use the same linear interpolation from either adjacent cell, avoiding global stitching and loop-topology failure modes.
- Emit world-space XYZ triangle vertices from Rust, including interpolated ground height, and build a thin terrain-conforming Godot mesh overlay.
- Fast path fully shadowed cells to two triangles and use fixed-size stack clipping buffers for partial cells; avoid per-triangle heap allocations.
- Preserve raster shading as the fallback/reference. Anti-bleed remains a separate receiver/sampling correctness task.
- Validation required: Cargo tests/build, Godot 4.7.2 parse/runtime, box/sphere/ellipsoid visual checks, polygon/raster boundary agreement, triangle count and upload cost at 1m grid scale.


### PR 26 (97): `0.03-26-97-PreAlpha` — SunField vector geometry correctness
**Status: superseded by PR #104.**

- Geometry contract: Rust exports each triangle as three world-space XYZ vertices. Godot converts each world-space vertex through the vector MeshInstance3D's `to_local()` before constructing ArrayMesh local-space vertices.
- Runtime validation rejects non-finite vertices and triangles whose 3D cross-product magnitude is at or below (10^{-8}) square-world-units (degenerate geometry, not a visual-size threshold). Diagnostics report invalid/degenerate counts and world-space Y bounds.
- Godot 4.7 ArrayMesh documentation is the reference for primitive triangle winding; verify the correct top-facing order with a deterministic test before changing winding. Reference: https://docs.godotengine.org/en/4.7/classes/class_arraymesh.html
- Do not add arbitrary vertex lift, polygon dilation, stroke width, or smoothing. Any depth bias must be justified by a documented renderer mechanism and a controlled z-fighting reproduction.
- Raster bleed remains a separate investigation: compare CPU scalar field samples, world-to-grid mapping, texture texel centers, receiver height and the shader's threshold function. Preserve PSSM and existing LOD policy until vector geometry is independently correct.
- Validation gates: Cargo tests/build; Godot 4.7.2 parse/runtime; flat plane, slope, box, sphere, ellipsoid and overlapping-canopy casters; sun/camera azimuth and elevation matrix; raster/polygon boundary comparison; target RX 580 upload/frame/memory measurements.


## PR 27 (98): `0.03-27-98-PreAlpha` — SunField projection and receiver correctness
**Status: merged.**

- Use `Terrain::height_at_mesh_surface` for SunField height snapshots. The function exactly interpolates the base terrain mesh's documented triangle split; keep the existing bilinear `height_at` unchanged for other callers.
- Test directional projection against analytic geometry in all eight horizontal octants. Do not change sweep direction signs absent a demonstrated mismatch.
- Polygon clipping now uses two triangles per field cell and an asymptotic-decider diagonal for saddle cases, rather than an averaged center sample. Shared cell edges use the same endpoint interpolation. This is a piecewise-linear scalar-field triangulation, not a full globally stitched Marching Squares polygonizer; further tests must compare coverage against an independent scalar-field reference.
- Raster and vector modes are mutually exclusive. Vector overlay alpha follows the same PSSM fade interval as the terrain shader (105–140m configuration), preventing the previous double-rendering and persistent-vector overlap. These values are shared constants, not independently tuned estimates.
- Remaining investigation: terrain LOD2/LOD4 receiver surfaces versus the base-LOD SunField snapshot; exact texel/receiver alignment and raster bleed; vector vertex conformity; road triangle casters. Godot 4.7 automatic mesh LOD uses a screen-space metric (affected by viewport resolution/FOV and LOD threshold), not a simple fixed camera-distance rule; do not infer the active terrain LOD from the ArrayMesh LOD key alone. Reference: https://docs.godotengine.org/en/4.7/tutorials/3d/mesh_lod.html and https://docs.godotengine.org/en/4.7/classes/class_arraymesh.html.
- Godot standard lighting/PSSM handles near surface shading and caster self-shadowing. Do not approximate this with translucent overlay planes.
- Hard constraints: no arbitrary lift, dilation, broad smoothing, guessed LOD changes, or unsupported performance claims.
- Validation gates: Cargo tests/build, Godot 4.7.2 parse/runtime, octant/shape/terrain-slope comparisons, LOD transition, and RX 580 measurements.


## PR 28 (99): `0.03-28-99-PreAlpha` — Terrain mesh sampling test correction
**Status: merged.**

- `Terrain::flat()` centers its world extent around the origin. Tests must translate local cell coordinates by `terrain.origin` before calling world-space height samplers.
- The one-cell test previously queried outside the terrain, triggering intentional edge clamping. The two-half-cell test also had an incorrect second-triangle expected height; corrected to 10.0.
- Production interpolation code is unchanged. Validate with `cargo test --workspace`.


## PR 29 (100): `0.03-29-100-PreAlpha` — SunField vector depth-overlap correction
**Status: draft / awaiting Godot runtime validation.**

- Godot 4.7 Forward+ uses reverse-Z. Its default depth test rejects a fragment at exactly the same depth as an existing opaque fragment. The vector overlay is alpha blended and deliberately coplanar with terrain, making this a direct candidate for the observed holes/fragments.
- The vector fragment shader now advances its output depth by exactly one representable float32 step toward the camera. This avoids an arbitrary world-space mesh lift and preserves depth testing against foreground casters.
- No polygon topology, scalar interpolation, threshold, smoothing, or raster path changes in this isolated fix.
- Validate in Godot 4.7.2 with flat terrain, slopes, box/sphere/ellipsoid casters, camera angle changes, and foreground occlusion. If holes remain, capture a depth diagnostic before changing polygon mathematics.
- References: https://docs.godotengine.org/en/4.7/tutorials/shaders/shader_reference/spatial_shader.html and https://docs.godotengine.org/en/4.7/engine_details/architecture/internal_rendering_architecture.html.


## PR 30 (101): `0.03-30-101-PreAlpha` — Terrain triangle test expected-height correction
**Status: superseded by PR #104.**

- The second-half sample uses triangle [b,d,c] at (tx,tz)=(0.75,0.75), giving barycentric weights 0.25, 0.50, 0.25.
- Vertex heights are 5, 15, and 10, so the expected rendered height is 11.25, not 10.0.
- Only the test expectation changes; production interpolation remains untouched. Validate with `cargo test --workspace`.


## PR 31 (102): `0.03-31-102-PreAlpha` — SunField vector receiver-triangle alignment
**Status: superseded by PR #104.**

- Terrain mesh cell indices are emitted as `[a,b,c]` and `[b,d,c]`, corresponding to SunField grid samples `[tl,tr,bl]` and `[tr,br,bl]`.
- Polygon extraction previously used `[tl,tr,br]` and `[tl,br,bl]` by default, and could change diagonals in saddle cells. That does not match the rendered receiver surface.
- Polygon extraction now clips against the exact fixed receiver mesh triangles. The bilinear asymptotic decider is removed from receiver geometry; a future scalar contour reconstruction must remain separate from receiver-surface interpolation.
- This corrects a confirmed geometry mismatch but is not yet claimed to solve all flat-ground fragmentation. Raster reconstruction, depth bias, threshold, and smoothing remain unchanged. Validate with Cargo tests and Godot flat/uneven terrain scenes.


## PR 32 (103): `0.03-32-103-PreAlpha` — Fixed-triangle polygon coverage test correction
**Status: superseded by PR #104.**

- The single-corner test field has one nonzero top-left sample. Under the terrain mesh's fixed diagonal, only triangle `[tl,tr,bl]` contains that sample; the other source triangle is entirely unshadowed.
- The clipped coverage therefore consists of one triangle. With corner depth 2 and threshold 1, the two intersected edges are each halved, yielding area 0.125 cell².
- Updated the test's triangle count and area reference only. Production polygon generation is unchanged. Validate with `cargo test --workspace`.


### PR 110 — Junction generation correctness corrections
- Full intersection patch generation is restricted to nodes with three or more connected approaches. A two-segment bend is not a junction.
- Connected approaches must agree on the shared endpoint elevation within 0.05 m; incompatible fixed endpoint heights cause explicit generation failure rather than averaging the conflict.
- Follow-up validation still needs to confirm boundary continuity, triangle winding/area, road-strip overlap, and visual behavior in Godot. The convex-hull footprint remains a temporary limitation.


### PR 111 — Road segment termination at junctions
- The junction footprint owns its carriageway surface. Approach road meshes terminate where the actual sampled centerline exits the junction footprint, rather than continuing underneath the junction fan.
- Apply the same endpoint trim interval to carriageway, shoulders, curbs, sidewalks, sidewalk caps, and markings so no road layer is left projecting through the patch.
- Two-arm bends remain ordinary roads and are not trimmed as full intersections.
- Validate acute/skewed approaches, curved approaches, unequal widths, short links, mild grades, all material batches, and endpoint continuity in Godot. Curved sidewalk returns and the longer-term non-convex footprint remain separate follow-up work.


### PR 114 (merged): `0.04-8-114-PreAlpha` — Shared junction solver foundation
- Replace the legacy convex-hull-only footprint with a shared solver for approach mouths, trim distances, graded surface triangles, curved curb/sidewalk returns, and lane-connector data.
- Keep material identity attached to approach sectors; reject incompatible endpoint heights and curb profiles rather than blending or selecting a maximum.
- Include two-arm bends except near-straight joins; preserve RHT lane direction conventions.
- Lane connectors are geometric data only in this PR; traffic routing integration is future work.
- Validation still required: acute/obtuse/near-parallel arms, 3–8 approaches, asymmetric widths and lanes, one-way roads, short/curved links, mild grades, material seams, winding/area/finite checks, Cargo workspace tests/build, and Godot 4.7.2 runtime inspection.


### PR 115 (merged): `0.04-9-115-PreAlpha` — Preserve junction mouth boundary vertices
- Keep collinear convex-perimeter vertices so sampled approach-mouth points remain explicit in the junction triangulation boundary.
- Verify exact mouth-to-road seam continuity, hull ordering, and exclusion of interior points.
- Run the focused regression, Cargo workspace tests/build, and Godot 4.7.2 visual validation.


### PR 116 (merged): `0.04-10-116-PreAlpha` — Restore junction rendering and intersection-aware debug paths
- Build junction surface and corner geometry before trimming approach meshes; never remove approach geometry unless the replacement layer exists.
- Normalize patch triangle and flat corner-quad winding for upward-facing rendering; retain seam samples with a strict convex hull plus ordered boundary-point reinsertion.
- Stop debug lane/sidewalk vectors at solved junction mouths, draw explicit lane connectors and curved sidewalk returns, and keep one-way arrows outside the junction footprint.
- Validate road/sidewalk continuity, surface visibility with project materials, acute and tight-angle corners, lane connector direction, Cargo workspace tests/build, GDExtension build, and Godot 4.7.2 runtime behavior.
- Follow-up moved to PR #117: side-specific adaptive sidewalk trimming, bounded return curves, winding correction, and crowded-corner validation.


### PR 117 (planned/in review): `0.04-11-117-PreAlpha` — Junction winding and adaptive sidewalk returns
- Match generated asphalt/concrete and flat sidewalk quad winding to Godot ArrayMesh front-face culling; keep lighting normals independently upward-facing.
- Separate sidewalk trim per approach side from road trim and the opposite sidewalk. Shallow adjacent arms receive additional run-out while long returns use bounded, nearly straight cubic connectors.
- Validate 3-, 4-, 5-, 6-, and 8-arm junctions; 10-degree and other acute approaches; asymmetric sidewalk widths; curved and short approaches; and combinations of crowded arms. Check that sidewalk curves do not cross or fold, road surfaces remain unchanged, and debug paths match rendered trims.
- Add filler-zone geometry (hatching/road markings) as a later presentation layer after the sidewalk/road trim boundaries are stable; filler must not overlap sidewalks or replace surface ownership.
- Run focused junction tests, `cargo test --workspace`, GDExtension build, and Godot 4.7.2 runtime/visual inspection before merge.


### PR 121 (planned/in review): `0.04-15-121-PreAlpha` — Road placement hitch reduction
- Keep graph/editor invalidation separate from rendered-road geometry invalidation so adding an isolated point does not rebuild the full road mesh.
- Cache road-node buffers by graph revision; validate snapping and node lookup after placement, splitting, deletion, movement, and save/load.
- Profile click handling, road intersection preview, Rust geometry generation, bridge buffer transfer, Godot tangent generation, and mesh assignment. If segment commits still hitch, move toward per-segment and per-junction cached mesh updates rather than repeatedly rebuilding the whole network.
- Stress-test road placement with increasing segment/node counts and auto-intersections enabled/disabled. Confirm node-only clicks do not trigger road mesh rebuilds and segment commits stay within a defined frame budget.

### PR 120 (planned/in review): `0.04-14-120-PreAlpha` — Shared rounded curb profile and stronger shallow-angle trim
- Use the same sampled rounded curb cross-section on straight approaches and junction returns; verify the curve bulges in the intended outward direction and matches exactly at junction mouths.
- Validate curb profile continuity, normals, winding, UVs, road/sidewalk material boundaries, and width/height behavior for both sides and curved approaches.
- Increase shallow-angle sidewalk run-out to a full-width tangent-based request while retaining a per-end segment cap; verify 10-degree and tighter approaches, short links, two junctions sharing one segment, and independent sidewalk-side trimming.
- Inspect the extreme-angle case in Godot for remaining protrusions, self-intersections, road-marking overrun, and hidden curb remnants. Run focused junction tests, `cargo test --workspace`, GDExtension build, and Godot 4.7.2 visual validation before merge.

### PR 119 (planned/in review): `0.04-13-119-PreAlpha` — Shaped curbs and skew-X intersection groundwork
- Replace the flat junction curb wall with a configurable profile: lower face inset toward the road, followed by an upper bevel into the sidewalk. Keep curb dimensions consistent between approach strips and junction returns.
- Treat elongated skew X-intersections as a named four-arm case: support long footprints, broad/pulled-back sidewalk corners, nearly straight sidewalk runs, and independent corner geometry rather than forcing symmetric compact returns.
- Add explicit crossing-region metadata before generating curb ramps. Each crosswalk needs a defined width, orientation, ramp run, gutter landing, and road-level endpoint; ramp geometry must meet the road flush and must interrupt the curb rather than pass beneath it.
- Ensure curb geometry is trimmed with its owning sidewalk side so extreme returns cannot leave hidden/back-face curb strips in the roadway. Road markings may still extend past the trim for now; track and test that separately.
- Validate ordinary flat intersections, 10-degree approaches, elongated skew X layouts, asymmetric corners, short links, and multi-arm cases. Check UV continuity through bends, cross-section endpoint continuity, finite geometry, and no curb/sidewalk overlap.
- Run focused junction tests, `cargo test --workspace`, GDExtension build, and Godot 4.7.2 runtime/visual inspection before merge.

### PR 118 (planned/in review): `0.04-12-118-PreAlpha` — Sidewalk debug centerline and junction cross-section alignment
- Debug sidewalk connectors must represent the pedestrian centerline (midpoint between inner and outer boundaries), not render both sidewalk edges as a path.
- Keep the transition between the road patch and independently trimmed curb edge road-colored; concrete belongs to the curb face and sidewalk surface, not a wide wedge across asphalt.
- Follow-up: implement explicit curb profile transitions with a sloped/beveled face and validate that curb, sidewalk inner edge, and approach-side cross-sections meet at identical endpoints/heights. Stress 10-degree approaches, opposite-side asymmetry, short links, and multi-arm intersections. Add filler markings only after these ownership boundaries are stable.
- Run focused junction tests, `cargo test --workspace`, GDExtension build, and Godot 4.7.2 runtime inspection before merge.


## Road rendering and editing performance

- [x] Add revision-keyed spatial indexes for node and segment snapping queries.
- [x] Use the indexed node-pick query in the road editor preview.
- [x] Align junction curb feet to the same cross-section boundaries as straight-road curbs.
- [x] Move road geometry generation to a revision-aware background worker using immutable graph/terrain snapshots.
- [x] Partition road meshes into 256 m spatial ownership chunks and retain unchanged chunk MeshInstances.
- [x] Generate only chunks whose segment/profile/endpoint-junction/terrain signatures changed; remove chunks that no longer own geometry.
- [x] Acknowledge chunk signatures only after successful main-thread application, and cap packed-array conversion plus uploads/removals at two chunks per frame.
- [ ] Split long segments across ownership chunks so their bounds and LODs remain spatially local instead of assigning the whole segment to its midpoint chunk.
- [ ] Generate and invalidate near/mid/far road LODs independently by spatial region.
- [ ] Use per-terrain-chunk revision signatures instead of invalidating every road chunk on any terrain edit.
- [ ] Replace full graph/terrain snapshot cloning and whole-graph signature scans with lower-cost immutable/COW snapshots or explicit dirty-chunk propagation.
- [x] Generate material-surface tangents on the road worker and upload them directly, retaining a fallback for malformed legacy data.
- [x] Keep the previous valid mesh visible while work is pending and reject stale worker results by monotonic world-aware render revision.
- [x] Profile snapshot-copy cost separately from background geometry generation.
- [ ] Profile large disconnected and connected networks in Godot before and after the renderer changes.

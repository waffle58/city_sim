# Planned Features

This document tracks intended near-term and future work. It is a planning reference, not a statement that these features are already implemented.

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
- Expand the eventual profile schema beyond the initial foundation. Treat the current profile fields as a starting point, not the final data contract. Plan for:
  - **Lane layout:** per-lane definitions, lane widths, placement/offsets, direction and default lane behavior, turn/merge behavior, and lane-specific metadata.
  - **Roadside geometry:** sidewalk count, placement, width and configuration; shoulders; medians and median configuration; curbs and other edge features.
  - **Surface and materials:** material identity/type, surface layers, texture/material parameters, and transitions between adjacent road sections.
  - **Intersections:** profile defaults and compatible intersection information, including lane connections, turning paths, markings, and intersection-specific geometry. Intersections will still need their own editable data where a profile alone is insufficient.
  - **Traffic and pedestrian infrastructure:** default traffic-light behavior/type and crosswalk type/markings. A city or road-section aesthetic override should be able to change traffic-light, street-light, and crosswalk appearance without editing the underlying road profile. Keep visual choices separate from the profile's structural defaults and traffic behavior.
  - **Structures and vertical construction:** pillar/support types and spacing; bridge under-road/underside types and properties; tunnel types, lining/portal properties, and other grade-separated road construction details.
  - **Extensibility:** use versioned, serializable profile data with stable identifiers and explicit defaults/migration rules, so future properties can be added without breaking existing saves. Avoid turning the profile into an unstructured bag of unrelated settings; group related data into coherent sub-configurations.
- Keep a clear ownership boundary: a road profile defines reusable structural and behavioral defaults, while save-level or road-section overrides can customize selected aesthetics (such as light fixture and crosswalk appearance) without forking or editing the profile. Only promote an override into a profile property when it genuinely changes the reusable road design or behavior.
- Road profiles, procedural road construction, and road surface texturing/materials are near-term foundations. Keep their data model and rendering pipeline coordinated with road geometry and intersections.
- Keep complex select-then-edit handles distinct from simple click-and-drag. Both workflows are intended to coexist; neither should silently replace the other.

### General cleanup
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

## Proposed PR sequence (#16–#24)

This is a working sequence for the next road-system milestones. PR numbers are planning labels, not a requirement to force unrelated work into a single change; adjust the order if implementation or research shows a better dependency sequence.

### Completed stabilization and editor-input work

- **PR #14 — Road ID compaction regression-test correction:** keep node 1 connected to a second segment, delete node 0 through the cascading node-delete path, then verify the new node retains ID 3 while occupying vector slot 2.
- **PR #15 — Restore right-click editor actions without losing camera orbit:** stationary right-click cancels road-chain creation or clears selection; right-drag begins camera orbit only after crossing a 6-pixel movement threshold. Shift+right-click remains available for editor actions.

### Road foundations and editing

- **PR #16 — Road editing research and interaction specification:** document Cities: Skylines road construction, Move It! selection/manipulation patterns, City Sim's current editor, and the proposed simple-drag versus complex-handle workflows. See [ROAD_EDITING_DESIGN.md](ROAD_EDITING_DESIGN.md).
- **PR #17 — Road geometry consolidation:** unify curve evaluation, derivatives/tangents, arc-length sampling, closest-point queries, splitting, intersection primitives, and serialization behavior for the existing curve types.
- **PR #19 — Reliable intersections and live preview:** combine intersection reliability with continuous automatic intersections during road dragging. Strengthen detection and graph topology for near-tangent crossings, multiple crossings, endpoint-adjacent intersections, overlapping roads, and nearby intersections; add regression coverage. Provide ghosted preview geometry for proposed splits/connections. Preview and commit must consume the same deterministic intersection result, and invalid or ambiguous results must not partially mutate the graph. Profile continuous recalculation and keep the preview responsive; optimize or constrain its update cadence rather than allowing unstable interaction.
- **PR #20 — Editable road profiles:** replace index-based road types with stable-ID, save-owned profiles; separate the decorative UI category from profile behavior; support lane count, travel direction, width, speed limit, surface, sidewalks, and shoulders; expose profile create/edit/delete and segment assignment APIs; preserve profile references through save/load and road splitting; include legacy save normalization and the endpoint-adjacent intersection test correction.
- **PR #21 — Road mesh and material improvements:** improve road-surface mesh generation, intersection surfaces, materials/texturing, and transitions across road types.

### Advanced road editing

- **PR #22 — Simple edit refinement:** revisit quadratic click-and-drag behavior, continuous-drag stability, and endpoint handling while preserving the simple workflow.
- **PR #23 — Complex road selection:** add click-to-select/highlight behavior without moving the road, plus persistent selection and deselection behavior.
- **PR #24 — Complex control editing:** reveal and manipulate curve control handles for selected roads; keep this workflow separate from simple click-and-drag.
- **Future — Circular-arc geometry:** add circular arcs as a first-class curve type across simulation geometry, sampling, tangents, length, closest-point queries, intersections, splitting, serialization, and bridge APIs.
- **Future — Arc and circular-road tools:** add arc handle editing and its optional dotted full-circle guide, then provide dedicated arc and circle/roundabout creation workflows.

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

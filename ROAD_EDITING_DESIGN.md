# Road Editing Research and Interaction Specification

Status: interaction specification with an active implementation. The editor supports independent road and move snapping, gentle tangent and distance assists, outward road-end trajectory rays with an adjustable 30-500 m reach (220 m default), bounded grid/spacing guides, camera-facing live measurements, profile-width placement ghosts, circular arcs, and selected-curve control handles. Two-arm bend markings now use trimmed approach mouths and curved solid/dashed connectors. Undo/redo and elevation-aware intersections remain future work.

## Purpose

Settle the interaction model and the responsibilities of the road data before expanding curve editing. The goal is to preserve the approachable, preview-first road construction of Cities: Skylines, borrow the precise selection and node manipulation patterns of Move It!, and keep City Sim's own simple-drag and complex-handle workflows distinct.

This is a study of documented player-facing behavior. It does not claim access to the source code or proprietary geometry algorithms of Cities: Skylines, Cities: Skylines II, or Move It!.

## Research findings

### Cities: Skylines (original)

The official manual documents four road-tool modes:

- Straight: place a straight connection.
- Curved: the first click places a bend point and the second click builds the road.
- Freeform: combines straight and curved road drawing.
- Upgrade: changes an existing road to another road type.

The manual also documents a zone-grid snapping option, a drag-to-plan endpoint preview for straight roads, a second click to commit, and right-click cancellation. One-way direction follows the order in which the road is drawn.

Useful interaction lessons:
- Keep placement as a preview-then-commit operation.
- Make cancellation available during construction.
- Separate the user's road-shape intent from the road type being placed.
- Make direction and snapping behavior visible rather than implicit.

The manual does not specify the curve mathematics, graph representation, intersection algorithm, or mesh-generation method.

Source: [Cities: Skylines User Manual — Roads](https://steamcdn-a.akamaihd.net/steam/apps/255710/manuals/CitiesSkylines-UserManual_EN.pdf)

### Cities: Skylines II

Colossal Order's Road Tools feature article documents:

- Grid placement using three clicks: starting corner, grid width, then grid length, with the grid preview visible during the final stage.
- Replace mode for modifying road add-ons such as grass, trees, wider sidewalks, and sound barriers without requiring each combination to be a separate base road.
- Parallel mode for creating a second road at a configurable offset while retaining the other road-drawing modes.
- Snapping options and road guides that display slope/elevation information.
- Automatic intersection creation where roads cross.
- Cut-and-fill and elevated road placement, with clearance requirements for roads crossing at different heights.
- Road categories and lane configurations, plus separate network tools for bus lanes, tram tracks, pedestrian infrastructure, and roundabouts.

Useful architectural lessons:
- Treat preview geometry and construction feedback as part of the tool, not as optional decoration.
- Keep road shape, road profile, elevation, and add-on features as separate concerns.
- Intersections are network/geometry results, not merely visual decals.
- A crossing should only become an intersection when the roads are actually intended to connect; grade separation and clearance matter once elevation is supported.

The article documents visible features, not the internal implementation.

Source: [Colossal Order — Cities: Skylines II Road Tools](https://www.paradoxinteractive.com/games/cities-skylines-ii/features/road-tools)

### Move It! (Cities: Skylines mod)

The Move It! Workshop description says it can select, move, and align objects including network nodes and segments. It explicitly notes that, for networks, the player must move nodes rather than segments.

The author's user guide documents:
- Left-click selection and Shift for multi-selection.
- Marquee selection with filters, including network node/segment filters.
- A step-over control for cycling through overlapping objects.
- Click-and-drag with the left mouse button to move the selected objects.
- Right-mouse drag to rotate a selection.
- Precision and low-detail modes while manipulating.
- Keyboard nudges, vertical movement, height alignment, and slope tools.
- For road/network height and position changes, select the nodes.

The guide also warns that its general slope tool is not suitable for very curved or spiral roads, pointing to a specialized network tool for those cases.

Important distinction: Move It! is a powerful network/object selection and transformation tool, not documented as a Bézier control-handle editor. Its useful lesson for City Sim is the separation between selecting network elements and manipulating the graph's nodes. It does not provide evidence for copying a particular curve-handle model.

Sources:
- [Move It! Workshop page](https://steamcommunity.com/sharedfiles/filedetails/?id=1619685021)
- [Move It! User Guide by Quboid](https://steamcommunity.com/sharedfiles/filedetails/?id=1999726060)

## What City Sim has today

This section is based on the repository state reviewed for this PR.

### Road data and geometry

- Unit contract: Rust road positions, widths, lengths, and terrain world coordinates are metres; the bridge copies horizontal values 1:1 into Godot's x/z plane, with no scene scale conversion. Terrain samples are 2 m apart and one raw height unit is 0.05 m. Editor measurements therefore report the same metres used by the road mesh and simulation.
- Road nodes have persistent IDs and 2D positions.
- Road segments refer to endpoint node IDs and a road-type index.
- Existing curve data supports straight segments (no curve value), quadratic Bézier curves (one control point), cubic Bézier curves (two control points), and circular arcs (signed sweep angle).
- Segment samples, cumulative sample distances, tangents, and total length are baked derived data; the sample arrays are skipped during serialization and rebuilt.
- The simulation owns road geometry and exposes road operations through the bridge. Godot is responsible for editor interaction and presentation.
- Moving nodes updates connected curve control points and rebakes road geometry.
- Simple segment dragging bends a road using a quadratic curve and a normalized grab parameter.

### Current editor interaction

- Select mode supports click selection, Shift-click multi-selection, node dragging, dragging a single segment to bend it, selected-curve control handles with dotted construction guides, and independent snapping controls while moving nodes or handles.
- Shift+right-click splits a segment.
- Plain right-click clears selection.
- Road mode supports road-chain construction, straight/quadratic/cubic/arc placement, separate node and road snaps, global and parent-relative angle snaps, gentle outward parent-tangent bias, endpoint-tangent curve alignment, grid and distance increments, projected trajectories from outward road-end tangents, live length/heading and arc-radius measurements, and translucent preview/grid/spacing aids. Distance rulers use thick dark-blue ribbons and labels that billboard toward the camera.
- Two-arm bends trim approach markings to the road mouths. Solid edge markings follow the sampled junction road-return boundary; center/lane markings use curved, phase-continuous connectors.
- Mixed-profile junctions retain curb corners across different curb widths/heights, and junction surface triangles continue to use each approach's material key.
- The Graphics panel, editor context panel, world actions, and performance HUD use separate viewport corners; the editor tools panel forwards wheel scrolling to its scroll container.
- The camera starts orbiting only after a right-button drag crosses a movement threshold; stationary right-click is reserved for editor actions.
- Escape also clears/cancels the relevant editor state.

### Gaps relevant to future design

- Existing simple drag behavior is provisional and has been reported as awkward, especially near endpoints.
- Intersection and auto-intersection behavior needs stronger reliability and a clearer preview/commit contract.
- There is no established transaction/undo system for road edits.

## Proposed interaction model

The following is the recommended direction for discussion and implementation. It intentionally does not prescribe exact pixel thresholds, colors, or final shortcut bindings.

### 1. Road construction: preview, commit, cancel

- Starting a road creates a transient preview, not a committed segment.
- Moving the pointer updates the preview.
- A valid click commits the current preview.
- Plain right-click cancels the current construction step/chain; Escape remains a keyboard cancellation path.
- Snapping targets and the chosen snap result should be visible before commit.
- If a placement creates intersections, show the proposed topology and geometry before committing it.
- Road type/profile and elevation mode should remain independent of the horizontal curve being drawn.

This follows the documented CS1 preview/commit/cancel pattern and the richer CS2 road-guide approach.

### 2. Simple edit: direct click-and-drag

This is the fast, low-friction workflow and must remain available even after complex editing exists.

- Hovering a segment highlights it.
- Pressing and dragging a segment beyond a small movement threshold starts simple editing; a click without meaningful movement must not reshape it.
- The grabbed point should remain under the cursor throughout the drag. Preserve a stable normalized curve parameter rather than a distance that changes as the curve length changes.
- The current quadratic Bézier approach is a provisional implementation, not a permanent mathematical constraint. Keep the interaction contract independent enough that the curve representation can be revised after geometry consolidation.
- The edit should be previewable and should not create intermediate topology changes that cannot be rolled back cleanly.
- Releasing the pointer ends the edit as one logical operation. A future undo system should treat the drag as one transaction.

Endpoint behavior must be explicit:
- Dragging near an endpoint should select/move the graph node only when the node itself is the intended target.
- Dragging the interior of a segment should reshape that segment, not move its endpoints.
- The selection/picking rules must make node-versus-segment priority predictable.

### 3. Complex edit: select first, then manipulate handles

This is a deliberate, more precise workflow and must coexist with simple drag.

- A click selects/highlights a road without changing its geometry.
- Selection persists until clicking empty space, right-clicking, pressing Escape, or changing tools.
- A selected curved segment reveals its editable control handles.
- Dragging a handle edits the curve; it does not move the endpoint nodes.
- A node handle represents graph topology: moving it moves the node and all attached segments, preserving connections.
- A segment control handle represents only that segment's curve shape.
- Handle visibility and hit targets should be limited to selected geometry so ordinary road placement and selection stay uncluttered.
- Multi-selection can later support moving multiple nodes together, following the useful Move It! pattern, but should not make a segment's curve handles ambiguous.

For existing curve types:
- Straight: no curve handle until the user explicitly converts it to a curve or uses the simple-drag workflow.
- Quadratic: one control handle.
- Cubic: two control handles.
- Circular arc: expose one on-arc handle; dragging it recalculates the signed sweep while preserving both endpoints.

### 4. Nodes, endpoints, snapping, and topology

A road endpoint is a graph node, not just a point in a segment's curve data.

- Moving a shared node must update every incident segment.
- Moving a segment control handle must not alter graph connectivity.
- Snapping an endpoint to an existing node is a topology operation. The preview must communicate whether the action will connect, split, or merely pass near an existing road.
- Do not silently connect roads solely because their screen-space or world-space positions are close.
- Persistent IDs remain the identity of nodes and segments; vector positions are storage details.
- Topology-changing operations should be atomic from the editor's perspective and leave the graph valid if rejected.

Move It!'s node-first network editing supports this distinction: for network geometry, the mod directs players to move nodes rather than treating a segment as an independently movable object.

### 5. Intersections and preview

Automatic intersections should be developed as a staged geometry/topology feature, not as a side effect hidden inside cursor movement.

- First make intersection detection and splitting reliable for committed geometry.
- Define the intersection result as a deterministic operation that can be evaluated without mutating the live road graph.
- Use that same result for the ghost preview and the eventual commit. Do not maintain separate approximate preview and commit algorithms.
- Ghost the proposed split points, resulting segments, and junction footprint. Invalid or ambiguous results should be visibly rejected rather than partially applied.
- Continuous auto-intersection during an existing-road drag is a later milestone. It should only ship if profiling shows that preview updates remain responsive and stable for realistic road counts.
- Grade separation must eventually prevent false intersections between roads that cross in plan view but do not connect in elevation.

This takes inspiration from CS2's documented automatic crossings and intersection placement while keeping City Sim's own implementation requirements explicit.

### 6. Geometry and data responsibilities

Keep the architecture boundary:

- Rust owns authoritative road nodes, segments, curve parameters, topology, and geometry calculations.
- Godot owns pointer interaction, selection state, transient previews, handle visuals, and camera controls.
- The bridge should expose clear queries and commands rather than duplicating geometry rules in GDScript.

The baked centerline remains a useful shared result for rendering, distance-based queries, and movement. Consolidation should establish one authoritative set of curve operations for:
- Position and derivative/tangent evaluation.
- Arc-length sampling and distance-to-parameter conversion.
- Closest-point queries.
- Splitting and endpoint/control-point updates.
- Intersection detection and splitting.
- Serialization and rebuilding of derived samples.

New curve types must participate in each shared operation above. Circular arcs now use the same evaluator for baking, tangent queries, intersection splitting, and serialization; do not make a curve type rendering-only.

## Recommended decisions

1. Keep simple click-and-drag and complex select-then-edit as separate, coexisting workflows.
2. Treat node movement and curve-handle movement as different operations with different topology effects.
3. Make construction and topology-changing edits preview-first and commit-second.
4. Keep intersection preview and committed intersection generation on the same calculation path.
5. Keep all authoritative geometry in Rust; keep editor visuals and transient interaction in Godot.
6. Consolidate the existing straight/quadratic/cubic geometry before adding circular arcs or expanding the handle editor.
7. Defer undo/redo implementation, but shape edits as logical transactions so it can be added without redesigning the editor.

## Suggested implementation sequence after this specification

1. Geometry consolidation for existing straight, quadratic, and cubic segments.
2. Intersection reliability and regression coverage.
3. Continuous auto-intersection during drag with ghost previews, gated by performance and preview/commit consistency.
4. Road profile/type and road mesh/material foundations.
5. Revisit simple drag behavior and endpoint picking using the agreed interaction contract.
6. Add persistent complex selection without moving roads.
7. Add control-handle editing for selected roads.
8. Add circular-arc geometry across the full road pipeline, then its handle and dedicated creation tools.

## Scope and validation

This document records the interaction design and current implementation constraints; code changes are validated in the owning Rust and Godot test/smoke workflows.

Review checklist for the next implementation PR:
- Existing straight, quadratic, and cubic behavior is inventoried before refactoring.
- Every geometry operation has a clear authoritative Rust implementation.
- Node movement and control-handle movement have separate APIs and tests.
- Preview calculations are side-effect free.
- A commit either applies a complete valid topology change or applies nothing.
- Tests cover endpoint-adjacent edits, shared nodes, repeated drag updates, split preservation, and near/overlapping intersections.
- Godot smoke tests cover plain click, drag threshold, node drag, segment drag, handle drag, right-click, Escape, and tool switching.

# Planned Features

This document tracks intended near-term and future work. It is a planning reference, not a statement that these features are already implemented.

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

## Implementation order
1. Change simple segment dragging to use a quadratic Bézier curve.
2. Add persistent selection and direct control-handle editing for complex edit mode.
3. Add circular-arc geometry throughout the simulation and bridge.
4. Add arc handle rendering/editing and the dotted circle guide.
5. Add dedicated arc and circle/roundabout creation tools.

## Scope notes
- Keep the simple drag workflow usable while complex handle editing is developed.
- Do not implement circular arcs as rendering-only geometry; all road geometry operations must agree.
- Preserve stable road and segment IDs through edits and save/load.


## Camera and navigation

### Standard city camera
- Perspective camera starting point: 60-degree vertical FOV, adjustable from 45 to 70 degrees. This is a moderate perspective starting point; tune against actual city scale and screen aspect ratios rather than treating it as a universal standard.
- Default view should be a comfortable elevated city overview (roughly 50–55 degrees downward pitch), with enough pitch range to inspect citizens and street-level activity.
- WASD moves across the ground plane relative to camera yaw; Shift accelerates movement.
- Q/E rotates yaw.
- Right-mouse drag orbits around a ground-plane focus point and tilts the camera; vertical look is mouse-driven, with pitch limits to prevent flipping or going below the ground.
- Shift+right-click is reserved for editor actions (ending a road chain / splitting a segment), avoiding a conflict with camera orbit.
- Middle-mouse drag pans the view in screen-relative ground-plane directions.
- Mouse wheel dollies the camera in/out by scaling orbit distance, with sensible near/far limits and speed scaling.
- Camera movement, pan, orbit, and zoom should remain smooth and frame-rate independent.
- Input bindings should eventually be configurable through a rebindable controls/settings layer.

### Future free camera
- Add an optional free/drone camera mode with full six-axis movement (forward/back, left/right, up/down) and free look.
- Free camera should be distinct from the standard city-builder camera, which remains ground-plane focused and easy to navigate.
- Provide a clear toggle between standard city camera and free camera, with predictable mode-specific controls.

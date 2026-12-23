# Project Updates

A chronological log of merged pull requests. Dates use the project's local date (America/Chicago).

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

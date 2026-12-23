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
- Introduced a `cargo verify` alias intended to run the workspace build and tests.

**Follow-up**
- The initial alias used shell-style command chaining, which Cargo aliases do not interpret as a shell. It was superseded by the xtask-based correction in PR #9.

## 2026-12-23 — [PR #10: Audit and fix persistent road node ID handling](https://github.com/waffle58/city_sim/pull/10)

**What changed**
- Changed `Sim::spawn_civ_at_node` to accept a persistent road node ID and resolve it through the road ID lookup map.
- Updated the bridge to convert randomly selected node vector positions into persistent IDs before calling the simulation API.
- Added regression tests for sparse IDs after compaction and unknown IDs.
- Added the proposed road-system milestone sequence to `PLANNED_FEATURES.md`.

**Why**
Persistent road IDs must not be confused with current vector positions. The bridge may select by vector position internally, but simulation APIs must receive stable IDs and resolve them explicitly.

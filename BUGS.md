# Known Non-Critical Bugs & Technical Debt

Recorded from the 2026-12-29 project analysis (`8861533`, `SAVE_VERSION = 20`, `0.04-24-126`). None of these are gamebreaking; tracked here for future cleanup.

---

## Functional & Correctness

- **Lowercase `cargo.toml` in bridge crate** (`crates/bridge/cargo.toml`) — should be `Cargo.toml`. Works on Windows, fails on case-sensitive filesystems (Linux/macOS CI).
- **One-way multi-edge mismatch in routing** (`crates/sim/src/sim.rs:843-853`) — `pathfinding::find_path` checks `roads.can_traverse`, but `Sim::route_segment` picks the cheapest segment between two nodes without checking directionality. On parallel one-way/two-way edges between the same nodes, citizens can be routed wrong-way.
- **Unchecked `markings` indexing in bridge** (`crates/bridge/src/lib.rs:1901, 1938`) — `create_road_profile` and `update_road_profile` index `markings[0..4]` without checking `markings.len() >= 5` (panics if GDScript passes fewer than 5 strings).
- **Worker profiler samples are lost** (`crates/sim/src/profiling.rs:20-59`, `crates/bridge/src/lib.rs:704`) — `profile_scope!` uses `thread_local!` storage, so `RustWorker/build_road_mesh_data` logged on the `road-mesh-worker` thread is never returned by `CityBridge::drain_profile_samples()` on the main thread.
- **`Sim::check_invariants()` not called at runtime** (`crates/sim/src/sim.rs:403-427`) — only invoked in unit tests, not after load or in debug assertions. `kill_civ` manually `swap_remove`s 11 separate `Vec`s.
- **Save version `19` gap** (`crates/sim/src/save.rs:322`) — `Sim::load` accepts versions `17`, `18`, and `20`, rejecting `19`.
- **Panics via `.expect()` / `.unwrap()` in non-test code** — `roads.rs:707, 909` (ID exhaustion), `roads.rs:1172-1255` (validated profile queries), `bridge/src/lib.rs:1442` (worker spawn), `bridge/src/lib.rs:2519` & `sim.rs:876, 878, 933`, `runner/src/main.rs:269, 289` (`to_str().unwrap()`).
- **Dev-only GDExtension library paths** (`godot/addons/city_sim/city_sim.gdextension`) — `res://../target/...` paths will need updating for exported builds.
- **Startup HUD overlap** (`godot/performance_monitor.gd`, `godot/hud.gd`) — `PerformanceHud` at `(12, 76)` (width `356`, height `>= 270`) overlaps `hud.gd` buttons (`20, 70..170`) and `inspect_panel` (`20, 230`) on launch.
- **Hotkeys steal text input** (`godot/editor_ui.gd`, `godot/debug_paths.gd`) — `Tab` (toggles `EditorUI` visibility) and `P` (toggles debug paths) do not check `gui_get_focus_owner()` for `LineEdit`/`TextEdit`.
- **Stale hover in Select mode** (`godot/select_editor.gd`) — caches only `mouse_pos` and `roads_revision`, not camera transform or `terrain_revision`, so panning/orbiting via WASD leaves hover highlights stale until the mouse moves.
- **Quadratic curve preview/creation omits `_snap_ctrl()`** (`godot/road_editor.gd`) — cubic curves apply `_snap_ctrl()` (`bridge.snap_curve_endpoint`), whereas quadratic click and preview use raw cursor positions.
- **Hidden profile creation feedback** (`godot/editor_ui.gd`) — `_create_new_profile_from_selection()` writes to `profile_status_label`, which lives inside the collapsed-by-default `profile_editor_box`.

---

## Performance & Scaling

- **Full `Roads` + `Terrain` clone per mesh request** (`crates/bridge/src/lib.rs:1693-1698`) — clones entire `Roads` graph (including baked samples/spatial buckets) and entire `Terrain` grid + edit history on every edit.
- **`Roads::move_nodes` calls `rebake_all()`** (`crates/sim/src/roads.rs:1013`) — rebakes every segment in the graph even when only one node moved.
- **`Roads::delete_segment` rebuilds full maps/adjacency** (`crates/sim/src/roads.rs:956`) — calls `rebuild_seg_map()` and `cleanup_orphans()` on every single deletion.
- **Linear O(n) scans** — `Sim::nearest_road_node` (`sim.rs:791-806`) scans all nodes instead of using `Roads::pick_node` spatial buckets; `civ_ids.iter().position` / `household_ids.iter().position` used throughout `sim.rs` and `bridge/src/lib.rs:2548`.
- **`Terrain::revert_source` O(E²) removal** (`crates/sim/src/terrain.rs:206-231`) — calls `self.edits.remove(i)` inside a loop.
- **Per-frame uncached GDScript work**:
  - `godot/destruction_editor.gd` raycasts and queries `CityBridge` every frame without mouse/camera/revision caching.
  - `godot/editor_ui.gd` calls `_refresh_road_panel()` and `_refresh_select_panel()` every frame unconditionally.
  - `godot/roads.gd` calls `request_road_mesh_buffer()` and `poll_road_mesh_buffer()` every frame even when geometry revision is unchanged.
  - `godot/select_editor.gd` rebuilds `ArrayMesh` highlight geometry on every segment drag step.

---

## Compiler Warnings (9 total as of `8861533`)

- **`sim` (lib test) — 2 warnings**: unused/overwritten variable `t`.
- **`city_bridge` (lib test) — 7 warnings**: unused import `Hasher` (×3), dead function `push_quad_with_normals`, unused fields on bridge/mesh structs, dead function `run_sunfield_worker`, unused field `sidewalk_cap_tangents`.

---

## Code Health, Duplication & Dead Code

- **Large files / functions**: `crates/bridge/src/lib.rs` (2,785 lines; `build_road_mesh_data` ~505 lines), `crates/sim/src/roads.rs` (2,624 lines), `crates/sim/src/sim.rs` (1,104 lines), `godot/editor_ui.gd` (927 lines).
- **Duplicated logic**:
  - `SpatialGrid` (`crates/sim/src/spatial.rs`, unused) vs `SpatialBuckets` (`crates/sim/src/roads.rs`).
  - Legacy road width migration in both `crates/sim/src/save.rs:95-101` and `crates/sim/src/roads.rs:584-598`.
  - `_make_ring()` and `_make_segment_highlight()` duplicated in `godot/select_editor.gd` and `godot/destruction_editor.gd`.
- **Dead / legacy code & unused assets**:
  - Stopped `SunField` channels/worker plumbing in `crates/bridge/src/lib.rs:1443-1450, 1614-1708`.
  - Orphaned doc comments for removed contour/mesh methods on `SunField::sample_ceiling` (`crates/sim/src/sun_field.rs:217-237`).
  - `#[allow(dead_code)]` functions `append_crosswalk_markings` and `append_lane_arrow_marking` (`crates/bridge/src/lib.rs:116-163`).
  - Empty `sidewalk_cap_tangents` vector omitted from `road_mesh_data_to_dictionary`.
  - `godot/sunfield_vector.gdshader.uid` (orphaned `.uid` with no `.gdshader`).
  - `godot/sunfield_terrain.gdshader` + `.uid` (unused in `terrain.gd` / `main.tscn`).
  - Unreferenced SVGs under `godot/assets/road/materials/shared/detail_variation.svg` and `markings/masks/{crosswalk,lane_arrow,stop_line}.svg`.
  - Unused `road_editor.gd._find_snap_node()` and no-op `tangent_snap_enabled` (`Alt+H`).
  - `cubes.gd._build_sites()` discards `site.kind` (float 13 of stride-13 buffer).
  - `shadow_test_tool.gd` still pushes debug casters to the stopped `SunField` worker; lacks `uid` in `main.tscn`.
  - `README.txt` (8-byte placeholder: `"City Sim"`).
  - `select_editor.gd:179` unnecessary iteration over `_hover_seg_mi.get_children()`.
  - `main.tscn` sets `Camera3D.fov = 55.0` and `DirectionalLight3D` transform, both immediately overwritten at runtime.
  - Duplicate entries in `crates/sim/src/names.rs` (intentional per `roadmap.md`).

---

## Repository Hygiene & Documentation Drift

- **Local remote name/URL**: remote `sim_test` points to `https://github.com/waffle58/sim_test` (redirects to `waffle58/city_sim`).
- **Stale open PR**: PR `#82` (`feat/0.03-13-82-shadow-calibration-and-baseline`, from the superseded `0.03` sequence).
- **No CI workflows**: 0 GitHub Actions runs/workflows configured.
- **Doc drift**:
  - `UPDATES.md` and `PLANNED_FEATURES.md` still list PRs `#125` and `#126` as "in progress / validation pending" though merged.
  - `roadmap.md` still cites `SAVE_VERSION = 17` (actual: `20`).
  - `godot/assets/road/materials/README.md` says concrete disables normal/AO maps, sidewalk joints are disabled, and meshes lack tangents — all outdated.
  - `godot/assets/road/materials/markings/README.md` says only center divider is emitted and edge lines are disabled — outdated.
  - `crates/bridge/src/lib.rs:2012` doc comment says `get_intersection_nodes_buffer` is used by `road_nodes.gd` (actually uses `get_road_nodes_buffer`).
  - `GRAPHICS_AUDIT.md` references older single-mesh `roads.gd`, `150 m` shadow distance (now `140.0 m`), and UI sliders that are hardcoded in `editor_ui._ready()`.

---

## Test Coverage Gaps

- `CityBridge` Godot-facing APIs (`init_world`, `tick`, chunk streaming/ack protocol, `create_road_profile`/`update_road_profile`, `drain_profile_samples`).
- `save.rs` load error paths, v17/v18 fixture roundtrips, household invariant checks, `cull_dead`.
- `Tunables` (`from_file`, `to_file`, `validate`, `set_field`), `profiling.rs`, `runner/src/main.rs`.
- `Sim::move_civs` Bézier-turn traversal and `route_segment` multi-edge directionality.
- `ElevationMode::Fixed` + `Terrain::apply_edit(RoadCarve)` interactions.

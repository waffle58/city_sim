# City Sim rendering architecture

Target: realistic at a glance, semi-realistic under scrutiny, judged against Cities: Skylines II and modded Cities: Skylines 1.
Baseline machine: RX 580 8 GB, Ryzen 5 3600, 32 GB RAM, 1920x1080, Godot 4.7.2 Forward+ (Vulkan).

## Budgets (baseline machine, 1080p, default quality)

| Item | Budget |
|---|---|
| Whole frame, every benchmark view | 60 fps minimum, GPU <= 14 ms |
| Terrain | 3.0 ms |
| Vegetation including its shadows | 5.0 ms |
| Water | 1.5 ms |
| Sky, fog, post | 2.5 ms |
| Main-thread work while flying | no frame over 25 ms after the first 5 s |
| VRAM | 3.5 GB |

## Coordinates

Metres. +x east, +z south, +y up. World y = elevation above sea + 500, so **the sea surface is y = 500**.
The drawn world is 80 km square centred on the origin; the playable square is 40 km. Sim terrain cells are 2 m.
Cape Flattery source image: 3900x3900 px, Web Mercator zoom 13, centre 48.236 N 124.630 W, about 12.73 m/px.
World (x,z) = (pixel - 1950) * metres_per_pixel, for both axes (the spline CSV's pixel_x/pixel_y use the same pixels).

## Map file: `.csmap` version 2

Little endian. Header: magic `CSMAP\0\x02\0` (8 bytes), `u64 id`, `f32 sea_level_y` (500.0, NaN = no sea), `u32 section_count`.
Each section: 4-byte ASCII tag, `u32 reserved=0`, `u64 byte_length`, payload. Unknown tags are skipped. Strings are `u16 length` + UTF-8.

| Tag | Payload |
|---|---|
| `HGT0`, `HGT1`, .. | finest first. `f32 origin_x, origin_z, spacing; u32 cols, rows; f32 offset, scale; u16 data[rows*cols]`. World y = offset + value*scale. HGT0: 8 m over the playable square plus a 512 m margin. HGT1: 32 m over 80 km. Coarser layers optional |
| `COLR` | ground colour from imagery. `f32 origin_x, origin_z, spacing; u32 side; u8 rgb[side*side*3]` sRGB, shadows and trees flattened out as far as practical, no black gaps. 4096 side covering 80 km or the playable square |
| `COL1` | optional, same layout as COLR, coarser, covering 80 km when COLR does not |
| `MASK` | `f32 origin_x, origin_z, spacing; u32 side; u8 rgba[side*side*4]`. R tree cover (0..255), G stand height (value*0.25 m), B bare rock / cliff, A beach sand / gravel. Covers 80 km, side 4096 |
| `RIVR` | `u32 count`, each: string name, `u8 kind` (0 river, 1 stream), `u32 n`, then n * `f32 x, z, surface_y, width, depth, speed`. Ordered downstream, surface_y never rises, points 8-25 m apart |
| `LAKE` | `u32 count`, each: string name, `f32 surface_y, max_depth`, `u32 ring_count`, each ring `u32 n`, n * `f32 x, z`. First ring is the shore, others are islands |
| `ROAD` | `u32 count`, each: string name, `u8 class` (0 trunk, 1 secondary, 2 tertiary, 3 unclassified, 4 residential, 5 service, 6 track, 7 rail), `u8 bridge`, `f32 width`, `u32 n`, n * `f32 x, y, z`, smoothed and resampled 8-25 m apart |

River beds, lake beds, the sea bed and road beds are already carved into the HGT layers. Version 1 files still load.

## Terrain: nested clipmap heights + quadtree grid

* Rust fills square windows of terrain on worker threads. Level k has texel size 2 m * 2^k, 512x512 texels, snapped so texel centres sit on multiples of the texel size times 2. Levels 0..8.
* Heights are `R32F` layers, normals `RG16F` (nx, nz), surface control `RGBA8`:
  R track/dirt road, G river-bank gravel and wetness, B paved-road shoulder, A cleared ground (no trees or grass; roads, rivers, bulldozed).
* One 32x32-quad grid mesh is drawn through a MultiMesh of frustum-culled quadtree nodes, with morphing between levels. Zero cracks, zero popping.
* Shared include `godot/world/terrain/terrain_clipmap.gdshaderinc` declares global uniforms and `float terrain_height(vec2 world_xz)`, used by every shader that must sit on the ground (trees, grass, water depth).
* Rust adds deterministic detail below the 8 m source spacing (erosion-like on slopes, nearly nothing on flats, none under roads or water). Picking, roads and rendering all use the same height function.

## Vegetation tiers

| Tier | Distance | Representation |
|---|---|---|
| 0 | 0-32 m | full mesh, wind, shadows |
| 1 | 32-100 m | reduced mesh, shadows |
| 2 | 100 m-2.6 km | octahedral impostor, normals + depth, lit like the mesh |
| 3 | beyond | canopy: a second skin on the terrain grid (`canopy.gdshader`), raised by stand height and shaded with a canopy texture baked from the same trees |

All transitions are dithered cross-fades. Ground height comes from `terrain_height()` in the vertex shader, so edits never leave trees floating.

## Editable vegetation and scatter

* Ground cover (grass, forest floor, needles) follows the ground material under it. A paint tool can override the material in any area.
* Trees can be planted and felled: `crates/sim/src/forest.rs`, calls in `crates/bridge/src/api/trees.rs`, tool `tree_tool.gd`. Natural trees stand on a fixed stem pattern (`forest::stems`), so a felled one is an empty stem, saved as tile and stem number in `forest/data.json`; **never change the pattern**. Brushed trees take stems of the same pattern, so holding the brush cannot stack them. A planted tree under a later road or lake is hidden, not deleted.
* Felled ground counts as cleared in clipmap levels 2 and up, which cuts it out of the distant canopy. Planted trees do not show there beyond the impostors' range.
* Light inside a wood (`in_wood()` in `canopy_light.gdshaderinc`, sun beams) reads `vegetation/wood_map.gd`: crowns counted from the trees drawn within about 1 km, so it follows felling, planting and roads. The map's tree-cover raster only decides ground materials and where trees grow.
* Boulders, logs and other large scatter: not editable yet.
* Base placement is read once per chunk (deterministic, from the treemaps and rules) and cached. Saves store only changes, per chunk: removed instance ids, added or moved instances (type, position, yaw, scale), and sparse paint tiles. Ids must stay stable across sessions and map re-bakes of the same template.
* Owners: foliage world-builder (placement, ids, rendering), mechanics game-builder (save format, tools, undo), UI (toolbar module). The two builders agree the bridge calls before writing them.

## Bridge render API (Rust class `WorldRender`, a RefCounted obtained by `CityBridge.get_world_render()`)

All heavy work runs on worker threads; polls are cheap and never block.

```
request_clipmap(camera: Vector3, min_level: int)          # call when the camera moves; recentres levels that need it
poll_clipmap() -> Dictionary                              # {} or {level, origin: Vector2, cell, side, height: PackedByteArray, normal: PackedByteArray, control: PackedByteArray}
pending_clipmap() -> int                                  # windows requested but not yet polled
get_terrain_nodes(camera, above, frustum: Array[Plane], reach) -> PackedFloat32Array   # MultiMesh transforms of the grid nodes to draw; above = camera height over ground
request_trees(chunk: Vector2i, chunk_size: float)         # chunk_size 256
poll_trees() -> Dictionary                                # {} or {chunk, species: Array[PackedFloat32Array]} MultiMesh buffers: 12 transform floats + 4 custom (tint, phase, height_m, stand age)
                                                          # also "wood": per 8 m square 2 bytes, crown area / ground area / 8 and that times height / 80 m
get_raster(tag: String) -> Dictionary                     # COLR/COL1/MASK: {origin: Vector2, spacing, side, data: PackedByteArray}
get_sea_level() -> float
get_river_chunks() -> Array[Dictionary]                   # {aabb, arrays (Mesh arrays)} UV = (across 0..1, metres downstream), COLOR = (speed/4, depth/8, bank fade, width/64), tangent = flow
get_lake_meshes() -> Array[Dictionary]                    # {aabb, arrays, surface_y, ports} ports = x, z, m3/s of each river in (+) or out (-)
get_player_lakes() -> Array[Dictionary]                   # the same plus id, for lakes the player made; rebuilt when get_player_lakes_revision() changes
get_map_road_chunks() -> Array[Dictionary]                # paved roads in ROAD: {aabb, arrays} UV = (across metres, along metres), COLOR.r = class/8
get_terrain_revision() -> int
take_dirty_regions() -> Array[Rect2]                      # world rects changed since the last call
take_dirty_trees() -> Array[Rect2]                        # the same where only trees were planted or felled
find_tree(x, z, reach), pick_tree(eye, ground) -> Dictionary   # nearest tree, or the one in sight; for CityBridge.fell_tree
```

Details the renderers rely on:

* Clipmap `origin` is the world position of the window's corner; rows run along +z. `side` is 512. Texels are stored wrapped: the texel for world `(x, z)` is at `(x / cell, z / cell) mod 512`, so shaders need no origin and nothing moves when a window is recentred. Once delivered, a level keeps the camera at least 192 texels away from its edges. Beyond the 80 km world the edge value repeats.
  Coarser levels are low-pass filtered, and lowered slightly where a river or paved road is narrower than a texel so the ground never covers them.
* `height` is float32, `normal` two float16 (nx, nz), `control` 4 bytes. After an edit the affected levels are simply delivered again.
* Tree transforms expect a mesh authored **1 m tall with its base at y = 0**: the basis is yaw * scale, Y scale = height in metres, XZ scale = height * a width factor (0.85..1.2). Translation y is the 2 m ground height. Any prefix of a species' instance list is an evenly spread thinning of the chunk. Empty species have an empty array. Re-request chunks that touch a dirty region.
* Front faces are clockwise (Godot's default); arrays are indexed and always hold VERTEX, NORMAL, TEX_UV, INDEX, plus TANGENT and COLOR where listed. Positions are world metres relative to the chunk's `origin: Vector3` (also in the dictionary); place the MeshInstance3D there. `aabb` is local.
* River bank fade (COLOR.b) is 0 at the ribbon's outer edge, which lies under the bank, and 1 in open water. It also falls to 0 where a river ends inside another one, a lake or the sea.
* Map road chunks also carry `bridge_arrays` (deck sides and piers, concrete) when the chunk has a bridge, otherwise an empty array.
* River chunks also carry `is_stream: bool` and `max_width: float`. Map road UV.x is signed from the centreline, COLOR.g = half width / 16, COLOR.b = gravel shoulder. Lake UV is world xz.
* Control R/G/B/A fade with distance to the spline. A also covers lake interiors, and roads the player built count as well. Ground that was only bulldozed is not marked cleared.
* Tree custom data is (tint 0..1, phase 0..1, height in metres, stand height / 60 clamped to 1). Tree chunk (cx, cz) covers [cx, cx+1) * chunk_size in x, and the same in z.
* `get_sea_level()` is NaN without a sea. Version 1 maps return their old water triangles as 2 km pieces through `get_lake_meshes()`.
* `take_dirty_regions()` covers terrain edits and road changes. Brushes never move the ground under a paved map road, so a trench across one stays dammed; `road_holds_ground(x, z, radius)` tells a tool so, for city roads too.

Tree species order: 0 Sitka spruce, 1 western hemlock, 2 Douglas-fir, 3 red alder, 4 young conifer, 5 snag.

Player lakes and flow (`crates/sim/src/lakes.rs`, `flow.rs`; calls in `crates/bridge/src/api/lakes.rs`):

* `probe_lake`, `preview_lake`, `create_lake`, `remove_lake`, `get_lake_at`, `get_lake_surface`. Only a spot and a level are saved, with the terrain. The shape follows from the ground: lakes refill after a terrain stroke, drain to a new outlet, and come back on undo. Largest lake 3 km2.
* `get_water_flow(x, z)`: kind, direction, speed and rate of the topmost water, for dams, sewage and overlays. Rivers use the map's data, lakes spread from their inlets to their outlets, and the shaders use the same formulas. No physics.
* Test: `tools/dev.sh godot res://dev/tests/lake_test.tscn`.

Existing `CityBridge` methods (roads, editing, citizens, saving, picking) keep their names.

## Simulation crate modules (`crates/sim/src`)

Root files keep the main structs, constructors and lookups and re-export the public items; outside paths stay `sim::roads::X`.

| Root | Modules |
|---|---|
| `roads.rs` | `roads/`: `profile` (road profiles), `curve`, `spatial` (index, picks), `geometry` (centreline, heights, lanes), `edit`, `split`, `crossings`, `dead_end`, `earthworks`, `grading` |
| `terrain.rs` | `terrain/`: `tiles`, `edits` (brushes), `persist`, `window` (renderer reads), `query` (heights, slope, raycast) |
| `sim.rs` | `sim/`: `population` (citizens, households), `tick`, `inspect` (read-only views), `routes`, `road_edit` (road edits that sync terrain and routes) |
| `highways.rs` | `highways/`: `designate` (which map roads, widths), `exits` (roads out of the city, derived from the map, not saved), `start` (starting patch) |
| `ids.rs` | `CitizenId`, `HouseholdId`, `IdMap` (id to row, never iterated, rebuilt on load), `public_code`. Ids are never reused and never a row number |

Modules start with `use super::*;`, so shared imports live in the root file. Tests sit beside them in `tests.rs` and `*_tests.rs`.

## Godot layout

| Path | Contents |
|---|---|
| `godot/app/` | `main.tscn`, `main.gd`, `menu.tscn`, `session.gd`, camera, quality settings |
| `godot/ui/` | theme, toolbar, panels, performance overlay |
| `godot/tools/` | editing tools (roads, select, bulldoze, terrain) |
| `godot/world/terrain/`, `water/`, `vegetation/`, `sky/`, `roads/` | one renderer each, with its shaders |
| `godot/assets/` | textures and models, each folder with a `SOURCES.md` giving origin and licence (CC0 preferred) of every asset: downloaded (link), created here (script or method) or combined (each input and how) |
| `godot/dev/` | benchmark and screenshot harness |

`main.gd` loads each renderer with `ResourceLoader.exists` and skips a missing one, so parts can be built separately.
Every renderer is a Node3D with `setup(bridge: Node, render: RefCounted, camera: Camera3D)`.
`main.gd` adds the renderer to the tree first, then calls `setup`. Optional methods, called when present:

* `pending_work() -> int`: requests and uploads still outstanding around the camera. The loading screen and the benchmark wait for 0.
* `set_time_of_day(hours: float)` on `sky.gd`, 0..24. Sky owns the sun, the WorldEnvironment and their shadow settings.
* `renderers["sky"].weather` (`sky/weather_state.gd`) is the one weather object: cloud amount, wind by region (8 x 8 over the map, blended), rain (unused). Scripts ask `wind_at(at)`; a raised `revision` means it changed. Shaders use `wind_at` and `wind_gust` of `weather.gdshaderinc`. Not saved.

The camera may be moved by anyone; renderers read `camera.global_position` each frame. During a benchmark it teleports between views.

Autoload `Quality` (`godot/app/quality.gd`) has signal `changed` and, for renderers: `shadow_quality` (0 off .. 3), `shadow_distance` (m), `tree_distance` (multiplier, 1.0 at Medium). Read it in `setup`, and again on `changed`. It applies render scale, anti-aliasing and shadow map sizes itself.

Terrain check: `tools/dev.sh godot res://dev/tests/terrain_test.tscn` looks for cracks in every view and during a fast flight, and prints the GPU cost of the terrain. Level distances live in both `terrain_clipmap.gdshaderinc` and `crates/bridge/src/render/nodes.rs`; change them together.
Benchmark: `tools/dev.sh godot res://dev/bench.tscn -- --label=mine --views=forest_mid,coast_cliffs --no-fly --time=14.0` writes `captures/<label>/*.png` and `stats.json`. Views live in `godot/dev/views.json`.
Interface and tool tests drive the game with synthetic input: `tools/dev.sh godot res://dev/tests/<name>.tscn` with `menu_test`, `flow_test`, `tools_test`, `tool_cost_test`, `camera_test` or `layout_test`; pictures go to `captures/tests/`.

## Building aids and review tools

* `godot/world/overlays/ground_overlay.gd` paints contours, slope, grid, brush footprint and an angle guide onto the depth buffer with one full-screen quad. It hugs any surface and is hidden while every aid is off. Tools should use it instead of their own ring or grid meshes. Test: `tools/dev.sh godot --script res://world/overlays/overlay_test.gd`.
* `python tools/compare/compare.py report captures/new [captures/old]` checks a benchmark run against the budgets and points out flat areas, tiling, crushed shadows and wash-out. The image measures are hints; look at the picture before acting on one.
* `python tools/compare/compare.py frames <folder>` finds detail popping in a slow, steady camera move.

## Working rules

* Work economically: see [AGENT_GUIDE.md](AGENT_GUIDE.md).
* The UI follows [UI_DESIGN.md](UI_DESIGN.md): mouse-reachable toolbars, menus and statistics, no "press this key" hints, every feature a registered module, and the full road type editor.
* Reference pictures, plant lists, street dimensions and checked findings are in `research/`. Use them, and the summary in [VISUAL_TARGETS.md](VISUAL_TARGETS.md), for proportions and colours; never ship a file from there.
* Run Godot and build the bridge only through `tools/dev.sh`; it holds a lock so runs never overlap and timings stay honest.
* Textures: BC-compressed with mipmaps, 2K at most unless measured and justified.
* A save is written to `X.tmp` (its `complete` marker last), the old one becomes `X.bak`, then `.tmp` becomes `X`; `X.bak.tmp` is a short-lived spare. `menu.gd` `recover_saves()` mends an interrupted swap.
* Saves in `saves/` belong to the player. Tests write to `target/test_worlds/` only.
* No git commits.
* The old renderer is in `backups/2026-12-31_pre_overhaul/` for reference only.

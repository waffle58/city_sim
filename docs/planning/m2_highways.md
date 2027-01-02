# M2/M3 design: Cape Flattery highways

Coordinates are (x, z) metres. Playable square is +-20000; nodes stop at +-19980 today.

## Designation (names as stored in `cape_flattery.csmap`)
| Route | Map names (class) | Type | Outside exit |
|---|---|---|---|
| SR 112 coast | `State Highway 112` west of (17463,-5713); `Bayview Avenue`, `Fort Street`, `3rd Avenue` (1) | 2 lanes, unchanged | via east leg |
| SR 112 east leg | `State Highway 112` from (17463,-5713) eastward | divided 2+2 | yes, (19980,-4418) |
| Forest valley highway | `Makah Passage` + `Makah Passage Road` (3, fills a gap), then `Sekiu River Road` (3) to SR 112 | 2 lanes | no (ends on SR 112) |
| Forest big highway | `Hoko Ozette Road`, class 2 ways only | divided 2+2 | yes, (19980,-2349) |

- Not designated: the class 3 `Hoko Ozette Road` south part, `Rayonier 5000 Mainline Road` (stays scenery), `Cape Flattery Road`, and the unnamed trunk in the SE corner (never enters the square).
- Hoko Ozette meets SR 112 only at (20995,-3536), outside the square. Inside it is a separate road component; accepted (no new geometry). Its west end stays a dead end.
- Makah Passage is the M1 spur road (240 m from the pad centre).

## Cross sections
| Profile | Total | Lanes | Shoulders (each side) | Median | Speed |
|---|---|---|---|---|---|
| `State Highway` (existing) | 8.7 m | 2 x 3.35 | 1.0 | 0 | 22 |
| `Divided Highway` (new) | 30.9 m | 4 x 3.65 | 2.44 outside | 11.4 | 27 |

- Median 11.4 m = 9.0 m grass + 1.2 m inside shoulder each side. **The 9.0 m grass width is our pick; WSDOT's rural median width is unverified** (Exh 1239-16 to 18 not read). No barrier (barrier rules unverified). Lane, shoulder values: `docs/research/wsdot_highways.md`.
- `median_width` is already counted inside `width`. No sidewalks or curbs.
- 2 to 2+2 changes happen at the (17463,-5713) node. No turn lanes, ramps or interchanges in M2/M3.

## Past the edge
- Every exit keeps its lane count through +-20000 to the end of the map road: scenery is drawn with the same width and median as the city segment.
- Clip a crossing span at exactly +-19980 (interpolate x, y, z) so the editable road meets the scenery with no gap. Today the split drops to the last inside sample.

## Connection record (`Roads::connections: Vec<OutsideConnection>`)
`id: u32`, `node_id: u32`, `route: String`, `position: [f32;3]`, `direction: [f32;2]` (unit, outward), `lanes_in: u8`, `lanes_out: u8`, `spawn_slot: u32` (reserved, unique, = id; no spawning built).
- As built: `highways/exits.rs`. Derived from the map for a new city and at load, one per edge crossing: two today (2+2 each). Not saved.
- The node and lanes are looked up when asked, so deleting the road ends the connection and rebuilding to the same spot restores it. `id` serves as the spawn slot.

## Files
M2 (first):
- `crates/sim/src/highways.rs`: designation table (name, class, optional x/z clip, profile kind) replaces the `is_highway()` filter; two profiles; edge clipping; records.
- `crates/sim/src/mapdata.rs`: `is_highway()` reads the same table (keep Trunk true for scenery). Note `tools/mapbake/grassland.py` has its own copy; leave it.
- Junction snap in `highways.rs`: Sekiu River Road meets SR 112 about 4 m off, but nodes merge only at 1 m. Snap a designated end within 8 m onto the other route and split it there.
- `crates/sim/src/roads.rs`, `save.rs`: the record, version.
- `crates/bridge/src/render/map_roads.rs`: city/scenery split by the table (per span, for the partial SR 112 leg); outside widths; exit marker (post or sign at each record). A bridge API call that lists records.
- `crates/sim/src/highways/map_tests.rs`, `godot/dev/tests/highway_test.gd` (segment bound 100..1500 will need raising).
- `highways/start.rs`: no edit; M1 owns start placement.

M3 (after M2):
- `roads.rs` (`Divided Highway` default preset), grass median strip in `crates/bridge/src/render/` road meshes, dead ends and junctions with a median, profile editor median control, terrain grading to the full 30.9 m (city segments use fixed heights and grade nothing today), bridge deck width.
- M2 may use the profile with `median_width` set before the grass is drawn.

## Verify
- `cargo test`: every table name matches at least one way (cape map test); each route is one connected chain; Sekiu and SR 112 share a node; exactly 2 records, each at |x| = 19980 with 2+2; old profiles unchanged; record survives save and load.
- `highway_test`: new segment count, both profile types present, reload.
- Report: list of exits with lane counts, printed from the records.
- Pictures: overview sheet with routes coloured and exits marked; both exits seen across the edge; the 2 to 2+2 node; median on a slope, a bridge and a dead end (junction contact sheet). Check the ground does not poke through the wider bed, inside and outside the edge.

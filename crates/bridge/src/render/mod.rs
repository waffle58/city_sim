//! Everything the Godot renderers draw: terrain windows, forests, water and
//! map roads. Heavy work runs on a few worker threads; Godot only polls.

mod clipmap;
mod map_roads;
mod mesh;
mod nodes;
#[cfg(test)]
mod test_world;
mod trees;
mod water;
mod workers;

use std::collections::HashMap;
use std::sync::Arc;

use godot::prelude::*;
use sim::Roads;
use sim::corridors::{Strip, StripKind};
use sim::mapdata::Raster;

use crate::CityBridge;
use trees::TreeKey;
use workers::{Statics, Workers, World};

/// Times the builders outside Godot; used by `examples/render_timings.rs`.
pub mod bench {
    pub use super::clipmap::{LEVELS, build as clipmap_level, recentred};
    pub use super::map_roads::chunks as road_chunks;
    pub use super::mesh::MeshData;
    pub use super::trees::{Coast, Site, build as tree_chunk};
    pub use super::water::{lakes, rivers};
}

type Rect = [f32; 4];

fn overlaps(a: &Rect, b: &Rect) -> bool {
    a[0] <= b[2] && a[2] >= b[0] && a[1] <= b[3] && a[3] >= b[1]
}

/// Built roads as they were last painted, to find what changed.
#[derive(Clone, PartialEq)]
struct PaintedRoad {
    profile: u32,
    width: f32,
    points: Arc<Vec<[f32; 2]>>,
    bounds: Rect,
}

#[derive(GodotClass)]
#[class(no_init, base = RefCounted)]
pub struct WorldRender {
    bridge: Gd<CityBridge>,
    workers: Workers,
    terrain_id: u64,
    terrain_revision: u32,
    roads_revision: u32,
    lakes_revision: u32,
    rivers_revision: u32,
    forest_revision: u32,
    /// Works out on its own thread where the sea reaches.
    sea: sim::sea::SeaWatch,
    painted: HashMap<u32, PaintedRoad>,
    /// Changed world areas not yet handed to Godot.
    dirty: Vec<Rect>,
    /// The same for trees planted or felled.
    dirty_trees: Vec<Rect>,
    tree_chunk_size: f32,
    /// Height ranges of the terrain windows handed to Godot.
    bounds: [Option<clipmap::TileBounds>; clipmap::LEVELS as usize],
    /// Combines terrain and road revisions across worlds.
    revision: i64,
}

impl WorldRender {
    pub fn for_bridge(bridge: Gd<CityBridge>) -> Gd<Self> {
        Gd::from_object(WorldRender {
            bridge,
            workers: Workers::new(),
            terrain_id: 0,
            terrain_revision: 0,
            roads_revision: 0,
            lakes_revision: 0,
            rivers_revision: 0,
            forest_revision: 0,
            sea: Default::default(),
            painted: HashMap::new(),
            dirty: Vec::new(),
            dirty_trees: Vec::new(),
            tree_chunk_size: 256.0,
            bounds: Default::default(),
            revision: 0,
        })
    }

    /// Hands the workers a new snapshot when the city's ground changed. Costs
    /// a few comparisons otherwise.
    fn sync(&mut self) {
        if !self.bridge.is_instance_valid() {
            return;
        }
        let mut bridge = self.bridge.bind_mut();
        let is_editing = bridge.terrain_stroke_id.is_some();
        let Some(sim) = bridge.sim.as_mut() else {
            return;
        };
        // Water settles once the brush is lifted.
        let mut flooded = Vec::new();
        if !is_editing {
            flooded = self.sea.poll(&mut sim.terrain).unwrap_or_default();
            sim.terrain.refresh_lakes();
        }
        let is_new = sim.terrain.instance_id() != self.terrain_id;
        let roads_changed = is_new || sim.roads.geometry_revision != self.roads_revision;
        let ground_changed = roads_changed || sim.terrain.revision != self.terrain_revision;
        let (trees, felled) = sim.forest.take_changes();
        let trees_changed = sim.forest.revision != self.forest_revision || !felled.is_empty();
        if !ground_changed && !trees_changed && flooded.is_empty() {
            return;
        }
        let mut dirty = merged(sim.terrain.take_dirty_regions());
        dirty.extend(merged(flooded));
        if roads_changed {
            let roads = painted_roads(&sim.roads);
            for (id, road) in &roads {
                if self.painted.get(id) != Some(road) {
                    dirty.push(road.bounds);
                }
            }
            for (id, road) in &self.painted {
                if roads.get(id) != Some(road) {
                    dirty.push(road.bounds);
                }
            }
            self.painted = roads;
        }
        let terrain = sim.terrain.snapshot();
        let previous = self.workers.world();
        let statics = match &previous {
            Some(world) if !is_new => Arc::clone(&world.statics),
            _ => Arc::new(Statics::default()),
        };
        let strips = match &previous {
            Some(world) if !roads_changed => Arc::clone(&world.built_roads),
            _ => Arc::new(workers::LazyRoads::new(road_strips(
                &sim.roads,
                &self.painted,
            ))),
        };
        (self.terrain_id, self.terrain_revision) = (sim.terrain.instance_id(), terrain.revision);
        self.roads_revision = sim.roads.geometry_revision;
        self.lakes_revision = terrain.lakes_revision;
        self.rivers_revision = terrain.rivers.revision;
        self.forest_revision = sim.forest.revision;
        let (edits, start) = (sim.forest.edits.clone(), sim.roads.start_area);
        drop(bridge);

        if is_new {
            let half = sim::mapimport::WORLD_SIZE_M * 0.5;
            dirty = vec![[-half, -half, half, half]];
        }
        if ground_changed {
            self.revision += 1;
        }
        self.workers.publish(
            World {
                terrain,
                built_roads: strips,
                trees: edits,
                start,
                statics,
            },
            (!is_new).then_some(dirty.as_slice()),
            &felled,
        );
        self.dirty.extend(dirty);
        if !is_new {
            self.dirty_trees.extend(trees);
        }
    }
}

fn describe_river(chunk: &water::RiverChunk) -> VarDictionary {
    let mut out = chunk.mesh.to_dictionary();
    out.set("is_stream", chunk.is_stream);
    out.set("max_width", chunk.max_width);
    out
}

fn describe_tree(tree: Option<trees::Tree>) -> VarDictionary {
    let mut out = VarDictionary::new();
    if let Some(tree) = tree {
        let [x, y, z] = tree.foot();
        let (planted, tile, stem) = match tree.key {
            TreeKey::Planted { id } => (i64::from(id), [0, 0], 0),
            TreeKey::Natural { tile, stem } => (-1, tile, i64::from(stem)),
        };
        out.set("at", Vector3::new(x, y, z));
        out.set("planted", planted);
        out.set("tile", Vector2i::new(tile[0], tile[1]));
        out.set("stem", stem);
    }
    out
}

/// x, z and rate in m3/s (negative for outlets) of each port in turn.
fn port_table(ports: &[sim::flow::Port]) -> PackedFloat32Array {
    let values = ports.iter().flat_map(|port| [port.at[0], port.at[1], port.rate]);
    values.collect()
}

/// Joins chunk rectangles that touch along a row, so a long road does not
/// report hundreds of them.
fn merged(rects: Vec<Rect>) -> Vec<Rect> {
    let mut out: Vec<Rect> = Vec::new();
    for rect in rects {
        match out.last_mut() {
            Some(last) if last[1] == rect[1] && (last[2] - rect[0]).abs() < 0.01 => {
                last[2] = rect[2]
            }
            _ => out.push(rect),
        }
    }
    out
}

fn painted_roads(roads: &Roads) -> HashMap<u32, PaintedRoad> {
    roads
        .segments
        .iter()
        .filter_map(|segment| {
            let width = roads.get_profile(segment.profile_id)?.width;
            let reach = width * 0.5 + 8.0;
            let bounds = segment.samples.iter().fold(
                [f32::MAX, f32::MAX, f32::MIN, f32::MIN],
                |b: Rect, p| {
                    [
                        b[0].min(p[0] - reach),
                        b[1].min(p[1] - reach),
                        b[2].max(p[0] + reach),
                        b[3].max(p[1] + reach),
                    ]
                },
            );
            let road = PaintedRoad {
                profile: segment.profile_id,
                width,
                points: Arc::clone(&segment.samples),
                bounds,
            };
            Some((segment.id, road))
        })
        .collect()
}

fn road_strips(roads: &Roads, painted: &HashMap<u32, PaintedRoad>) -> Vec<Strip> {
    let mut strips = Vec::new();
    for road in painted.values() {
        let paved = roads
            .get_profile(road.profile)
            .is_none_or(|p| p.surface != "gravel" && p.surface != "dirt");
        // Curves are sampled every 25 cm; a few metres are enough to paint.
        let step = (road.points.len() / 64).max(1);
        let mut from = road.points[0];
        let last = road.points.len() - 1;
        for i in (step..last).step_by(step).chain([last]) {
            let to = road.points[i];
            strips.push(Strip {
                kind: StripKind::BuiltRoad { paved },
                a: from,
                b: to,
                y: [0.0; 2],
                half_width: [road.width * 0.5; 2],
                depth: 0.0,
                owner: 0,
            });
            from = to;
        }
    }
    strips
}

fn rect_array(rects: Vec<Rect>) -> Array<Rect2> {
    let corners = |r: &Rect| (Vector2::new(r[0], r[1]), Vector2::new(r[2], r[3]));
    let rects = rects.iter().map(corners);
    rects.map(|(low, high)| Rect2::from_position_end(low, high)).collect()
}

fn raster_dictionary(raster: &Raster) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set("origin", Vector2::new(raster.origin[0], raster.origin[1]));
    out.set("spacing", raster.spacing);
    out.set("side", raster.side as i64);
    out.set("data", &PackedByteArray::from(raster.data.as_slice()));
    out
}

#[godot_api]
impl WorldRender {
    /// Recentre the terrain windows that need it around a camera, skipping
    /// levels finer than `min_level`.
    #[func]
    fn request_clipmap(&mut self, camera: Vector3, min_level: i32) {
        self.sync();
        self.workers
            .recentre([camera.x, camera.z], min_level.max(0) as u32);
    }

    /// The next finished terrain window, or an empty dictionary.
    #[func]
    fn poll_clipmap(&mut self) -> VarDictionary {
        self.sync();
        let mut out = VarDictionary::new();
        let Some(level) = self.workers.take_level() else {
            return out;
        };
        let cell = clipmap::window(level.level, level.corner).texel();
        out.set("level", level.level as i64);
        out.set(
            "origin",
            Vector2::new(level.corner[0] as f32 * cell, level.corner[1] as f32 * cell),
        );
        out.set("cell", cell);
        out.set("side", clipmap::SIDE as i64);
        let bytes = |data: &[u8]| PackedByteArray::from(data);
        out.set("height", &bytes(bytemuck::cast_slice(&level.height)));
        let normal: &[u16] = half::slice::HalfFloatSliceExt::reinterpret_cast(&level.normal[..]);
        out.set("normal", &bytes(bytemuck::cast_slice(normal)));
        out.set("control", &bytes(level.control.as_flattened()));
        out.set("dry", &bytes(&level.dry));
        self.bounds[level.level as usize] = Some(level.bounds);
        out
    }

    /// Terrain windows requested but not yet polled. One more until a new city
    /// knows where its sea is, as low ground is drawn wet up to then.
    #[func]
    fn pending_clipmap(&mut self) -> i64 {
        self.sync();
        let world = self.workers.world();
        let has_mask = world.is_some_and(|world| world.terrain.sea_mask().is_some());
        self.workers.levels_pending() as i64 + i64::from(self.sea.is_busy() && !has_mask)
    }

    /// Terrain grid nodes to draw, as a MultiMesh transform buffer. `above` is
    /// the camera's height over the ground. An empty `frustum` culls nothing;
    /// `reach` limits the distance in metres.
    #[func]
    fn get_terrain_nodes(
        &self,
        camera: Vector3,
        above: f32,
        frustum: Array<Plane>,
        reach: f32,
    ) -> PackedFloat32Array {
        let planes = frustum.iter_shared();
        let view = nodes::View {
            camera: [camera.x, camera.z],
            above,
            planes: planes
                .map(|p| [p.normal.x, p.normal.y, p.normal.z, p.d])
                .collect(),
            reach,
        };
        PackedFloat32Array::from(nodes::select(&view, &self.bounds))
    }

    /// Queue the forest of the chunk covering `chunk * chunk_size` onwards.
    /// Chunks closest to the last clipmap camera are built first. All callers
    /// use one size.
    #[func]
    fn request_trees(&mut self, chunk: Vector2i, chunk_size: f32) {
        self.sync();
        if chunk_size >= 16.0 && chunk_size <= 4096.0 {
            self.tree_chunk_size = chunk_size;
            self.workers.request_trees([chunk.x, chunk.y], chunk_size);
        }
    }

    /// The next finished forest chunk, or an empty dictionary. Its "wood" is
    /// the crown cover of every 8 m, see `trees::wood`.
    #[func]
    fn poll_trees(&mut self) -> VarDictionary {
        self.sync();
        let mut out = VarDictionary::new();
        let Some((chunk, trees)) = self.workers.take_trees() else {
            return out;
        };
        let species: Array<PackedFloat32Array> = trees
            .iter()
            .map(|buffer| PackedFloat32Array::from(buffer.as_slice()))
            .collect();
        out.set("chunk", Vector2i::new(chunk[0], chunk[1]));
        out.set("species", &species);
        let wood = trees::wood(&trees, chunk, self.tree_chunk_size);
        out.set("wood", &PackedByteArray::from(wood));
        out
    }

    /// World rectangles (x, z) where trees were planted or felled since the last
    /// call. The ground there is as it was.
    #[func]
    fn take_dirty_trees(&mut self) -> Array<Rect2> {
        self.sync();
        rect_array(std::mem::take(&mut self.dirty_trees))
    }

    /// The tree standing closest to a spot, {} when none is within `reach`
    /// metres: {at: Vector3, planted: id or -1, tile: Vector2i, stem}. Pass it
    /// to `CityBridge.fell_tree`.
    #[func]
    fn find_tree(&mut self, x: f32, z: f32, reach: f32) -> VarDictionary {
        self.sync();
        // Far-off and non-finite places hold no trees.
        if !(x.abs() < 1.0e5 && z.abs() < 1.0e5 && reach.abs() <= 100.0) {
            return VarDictionary::new();
        }
        let world = self.workers.world();
        describe_tree(world.and_then(|world| trees::nearest(&world.tree_site(), [x, z], reach)))
    }

    /// Like `find_tree`, for the tree seen in front of a spot on the ground.
    #[func]
    fn pick_tree(&mut self, eye: Vector3, ground: Vector3) -> VarDictionary {
        self.sync();
        if !(eye.length() < 1.0e6 && ground.length() < 1.0e6) {
            return VarDictionary::new();
        }
        let (eye, ground) = (eye.to_array(), ground.to_array());
        let world = self.workers.world();
        describe_tree(world.and_then(|world| trees::in_sight(&world.tree_site(), eye, ground)))
    }

    /// Map pictures: `COLR`, `COL1` or `MASK`; empty when the map has none.
    #[func]
    fn get_raster(&mut self, tag: GString) -> VarDictionary {
        self.sync();
        let Some(world) = self.workers.world() else {
            return VarDictionary::new();
        };
        let raster = world.terrain.map().and_then(|map| {
            match tag.to_string().as_str() {
                "COLR" => &map.color,
                "COL1" => &map.color_far,
                "MASK" => &map.mask,
                _ => &None,
            }
            .as_ref()
        });
        raster.map_or_else(VarDictionary::new, raster_dictionary)
    }

    /// World y of the sea surface; NaN when the map has no sea.
    #[func]
    fn get_sea_level(&mut self) -> f32 {
        self.sync();
        self.workers
            .world()
            .and_then(|world| world.terrain.map()?.sea_level)
            .unwrap_or(f32::NAN)
    }

    #[func]
    fn get_river_chunks(&mut self) -> Array<VarDictionary> {
        self.sync();
        let Some(world) = self.workers.world() else {
            return Array::new();
        };
        world.rivers().iter().map(describe_river).collect()
    }

    /// Changes whenever `get_player_rivers` does.
    #[func]
    fn get_player_rivers_revision(&mut self) -> i64 {
        self.sync();
        self.rivers_revision as i64
    }

    /// Like `get_river_chunks`, for the rivers the player drew.
    #[func]
    fn get_player_rivers(&mut self) -> Array<VarDictionary> {
        self.sync();
        let Some(world) = self.workers.world() else {
            return Array::new();
        };
        let chunks = water::player_rivers(&world.terrain.rivers);
        chunks.iter().map(describe_river).collect()
    }

    #[func]
    fn get_lake_meshes(&mut self) -> Array<VarDictionary> {
        self.sync();
        let Some(world) = self.workers.world() else {
            return Array::new();
        };
        world
            .lakes()
            .iter()
            .map(|lake| {
                let mut out = lake.mesh.to_dictionary();
                out.set("surface_y", lake.surface_y);
                let ports = match (lake.source, world.terrain.ground()) {
                    (Some(i), Some(ground)) => ground.flow().lake_ports(i),
                    _ => &[],
                };
                out.set("ports", &port_table(ports));
                out
            })
            .collect()
    }

    /// Changes whenever `get_player_lakes` does.
    #[func]
    fn get_player_lakes_revision(&mut self) -> i64 {
        self.sync();
        self.lakes_revision as i64
    }

    /// Like `get_lake_meshes`, for the lakes the player made, each with its `id`.
    #[func]
    fn get_player_lakes(&mut self) -> Array<VarDictionary> {
        self.sync();
        let Some(world) = self.workers.world() else {
            return Array::new();
        };
        let lakes = world.terrain.lakes.iter();
        lakes
            .filter_map(|lake| {
                let shape = lake.shape.as_ref()?;
                let mut out = water::sheet(&shape.sheet, shape.lake.surface_y).to_dictionary();
                out.set("id", lake.id);
                out.set("surface_y", shape.lake.surface_y);
                out.set("ports", &port_table(&shape.ports));
                Some(out)
            })
            .collect()
    }

    #[func]
    fn get_map_road_chunks(&mut self) -> Array<VarDictionary> {
        self.sync();
        let Some(world) = self.workers.world() else {
            return Array::new();
        };
        world
            .map_roads()
            .iter()
            .map(|chunk| {
                let mut out = chunk.mesh.to_dictionary();
                out.set("bridge_arrays", &chunk.bridges.to_arrays());
                out.set("highway_arrays", &chunk.highways.to_arrays());
                out
            })
            .collect()
    }

    /// Changes whenever the ground or the roads on it do.
    #[func]
    fn get_terrain_revision(&mut self) -> i64 {
        self.sync();
        self.revision
    }

    /// World rectangles (x, z) changed since the last call.
    #[func]
    fn take_dirty_regions(&mut self) -> Array<Rect2> {
        self.sync();
        rect_array(std::mem::take(&mut self.dirty))
    }
}

#[cfg(test)]
mod start_patch_tests {
}

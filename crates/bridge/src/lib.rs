//! The Godot side of the city: one node that owns the simulation, and the
//! render services built on it.

mod api;
mod map_importer;
pub mod render;
mod road_mesh;

use std::collections::HashMap;

use godot::classes::Node;
use godot::prelude::*;
use sim::Sim;

use road_mesh::{RoadMeshJob, RoadMeshResult, run_road_mesh_worker};

struct BridgeExtension;

#[gdextension]
unsafe impl ExtensionLibrary for BridgeExtension {}

#[derive(GodotClass)]
#[class(base = Node)]
pub struct CityBridge {
    sim: Option<Sim>,
    world_render: Option<Gd<render::WorldRender>>,
    accumulator: f64,
    paused: bool,
    speed: f64,
    loaded_path: Option<String>,
    load_error: String,
    road_mesh_request_tx: std::sync::mpsc::SyncSender<RoadMeshJob>,
    road_mesh_result_rx: std::sync::mpsc::Receiver<RoadMeshResult>,
    road_mesh_requested_revision: u64,
    road_mesh_revision_serial: std::cell::Cell<u64>,
    road_mesh_seen_roads_revision: std::cell::Cell<u32>,
    road_mesh_seen_terrain_revision: std::cell::Cell<u32>,
    terrain_stroke_id: Option<i64>,
    probed_hollow: Option<api::lakes::ProbedHollow>,
    road_undo: std::collections::VecDeque<(i64, sim::RoadSnapshot)>,
    road_undo_serial: i64,
    road_mesh_chunk_signatures: HashMap<(i32, i32), u64>,
    road_mesh_pending_result: Option<RoadMeshResult>,
    base: Base<Node>,
}

#[godot_api]
impl INode for CityBridge {
    fn init(base: Base<Node>) -> Self {
        let (road_mesh_request_tx, road_mesh_request_rx) =
            std::sync::mpsc::sync_channel::<RoadMeshJob>(1);
        let (road_mesh_result_tx, road_mesh_result_rx) =
            std::sync::mpsc::sync_channel::<RoadMeshResult>(1);
        std::thread::Builder::new()
            .name("road-mesh-worker".into())
            .spawn(move || run_road_mesh_worker(road_mesh_request_rx, road_mesh_result_tx))
            .expect("failed to start road mesh worker");
        Self {
            sim: None,
            world_render: None,
            accumulator: 0.0,
            paused: false,
            speed: 1.0,
            loaded_path: None,
            load_error: String::new(),
            road_mesh_request_tx,
            road_mesh_result_rx,
            road_mesh_requested_revision: u64::MAX,
            road_mesh_revision_serial: std::cell::Cell::new(0),
            road_mesh_seen_roads_revision: std::cell::Cell::new(u32::MAX),
            road_mesh_seen_terrain_revision: std::cell::Cell::new(u32::MAX),
            terrain_stroke_id: None,
            probed_hollow: None,
            road_undo: Default::default(),
            road_undo_serial: 0,
            road_mesh_chunk_signatures: HashMap::new(),
            road_mesh_pending_result: None,
            base,
        }
    }
}

#[godot_api]
impl CityBridge {
    /// The renderers' view of this world; the same object every time.
    #[func]
    fn get_world_render(&mut self) -> Gd<render::WorldRender> {
        if self.world_render.is_none() {
            self.world_render = Some(render::WorldRender::for_bridge(self.to_gd()));
        }
        self.world_render.clone().expect("just created")
    }

    #[func]
    fn drain_profile_samples(&self) -> Array<VarDictionary> {
        let mut out = Array::<VarDictionary>::new();
        for sample in sim::drain_profile_samples() {
            let mut item = VarDictionary::new();
            item.set("name", sample.name);
            item.set("calls", sample.calls as i64);
            item.set("total_ms", sample.total_ns as f64 / 1_000_000.0);
            item.set(
                "average_ms",
                sample.total_ns as f64 / sample.calls.max(1) as f64 / 1_000_000.0,
            );
            item.set("max_ms", sample.max_ns as f64 / 1_000_000.0);
            out.push(&item);
        }
        out
    }

    #[func]
    fn init_world(&mut self, save_path: GString) {
        let path = save_path.to_string();
        match Sim::load(&path) {
            Ok(s) => {
                godot_print!("bridge: loaded {} civs from {}", s.civs(), path);
                self.sim = Some(s);
                self.road_mesh_requested_revision = u64::MAX;
                self.road_mesh_seen_roads_revision.set(u32::MAX);
                self.road_mesh_seen_terrain_revision.set(u32::MAX);
                self.road_mesh_chunk_signatures.clear();
                self.road_mesh_pending_result = None;
                self.loaded_path = Some(path);
                self.load_error.clear();
            }
            Err(e) => {
                // The player is shown the reason, so this is no engine error.
                godot_print!("bridge: load failed: {}", e);
                self.load_error = e.to_string();
            }
        }
    }

    #[func]
    fn tick(&mut self, delta: f64) -> bool {
        let _profile_scope = sim::ProfileScope::new("RustBridge/tick");
        if self.paused {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };

        self.accumulator += delta * self.speed;

        let tick_len = 1.0 / sim::TICKS_PER_SECOND;
        let budget = std::time::Duration::from_millis(8);
        let start = std::time::Instant::now();
        let mut ticked = false;
        while self.accumulator >= tick_len {
            sim.tick();
            self.accumulator -= tick_len;
            ticked = true;
            if start.elapsed() >= budget {
                break;
            }
        }
        // Still far behind after spending the budget: drop the backlog instead of spiralling.
        if self.accumulator > tick_len * 10.0 {
            self.accumulator = 0.0;
        }
        ticked
    }

    #[func]
    fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if !paused {
            self.accumulator = 0.0;
        }
    }

    #[func]
    fn set_speed(&mut self, speed: f64) {
        self.speed = speed.clamp(0.1, 20.0);
    }

    #[func]
    fn is_paused(&self) -> bool {
        self.paused
    }

    #[func]
    fn get_speed(&self) -> f64 {
        self.speed
    }

    #[func]
    fn save_world(&self) -> bool {
        let Some(sim) = self.sim.as_ref() else {
            godot_error!("save_world: no sim loaded");
            return false;
        };
        let Some(path) = self.loaded_path.as_deref() else {
            godot_error!("save_world: no loaded_path set");
            return false;
        };
        match sim.save(path) {
            Ok(()) => {
                godot_print!("bridge: saved to {}", path);
                true
            }
            Err(e) => {
                godot_error!("bridge: save failed: {}", e);
                false
            }
        }
    }

    /// Saves under a folder that holds no city yet and makes it the open one.
    #[func]
    fn save_world_as(&mut self, save_path: GString) -> bool {
        let Some(sim) = self.sim.as_ref() else {
            godot_error!("save_world_as: no sim loaded");
            return false;
        };
        let path = save_path.to_string();
        match sim.save_new(&path) {
            Ok(()) => {
                self.loaded_path = Some(path);
                true
            }
            Err(e) => {
                godot_error!("bridge: save as failed: {}", e);
                false
            }
        }
    }

    /// Why the last `init_world` failed, "" when it did not.
    #[func]
    fn get_load_error(&self) -> String {
        self.load_error.clone()
    }

    #[func]
    fn get_loaded_path(&self) -> String {
        self.loaded_path.clone().unwrap_or_default()
    }
}

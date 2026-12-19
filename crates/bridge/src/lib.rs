use godot::prelude::*;
use godot::classes::Node;
use sim::Sim;

struct BridgeExtension;

#[gdextension]
unsafe impl ExtensionLibrary for BridgeExtension {}

#[derive(GodotClass)]
#[class(base = Node)]
struct CityBridge {
    sim: Option<Sim>,
    accumulator: f64,
    paused: bool,
    speed: f64,
    loaded_path: Option<String>,
    base: Base<Node>,
}

#[godot_api]
impl INode for CityBridge {
    fn init(base: Base<Node>) -> Self {
        Self {
            sim: None,
            accumulator: 0.0,
            paused: false,
            speed: 1.0,
            loaded_path: None,
            base,
        }
    }
}

#[godot_api]
impl CityBridge {
    #[func]
    fn init_world(&mut self, save_path: GString) {
        let path = save_path.to_string();
        match Sim::load(&path) {
            Ok(s) => {
                godot_print!("bridge: loaded {} civs from {}", s.civs(), path);
                self.sim = Some(s);
                self.loaded_path = Some(path);
            }
            Err(e) => godot_error!("bridge: load failed: {}", e),
        }
    }

    #[func]
    fn tick(&mut self, delta: f64) -> bool {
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
    fn get_render_buffer(&self) -> PackedFloat32Array {
        let Some(s) = &self.sim else {
            return PackedFloat32Array::new();
        };
        let n = s.civs() as usize;
        let mut buf = Vec::with_capacity(n * 12);
        for i in 0..n {
            let p = s.civ_pos_at(i);
            buf.extend_from_slice(&[
                1.0, 0.0, 0.0, p[0],
                0.0, 1.0, 0.0, 0.5,
                0.0, 0.0, 1.0, p[1],
            ]);
        }
        PackedFloat32Array::from(buf.as_slice())
    }

    #[func]
    fn get_sites_buffer(&self) -> PackedFloat32Array {
        let Some(s) = &self.sim else {
            return PackedFloat32Array::new();
        };
        let n = s.site_count() as usize;
        // 13 floats per site: 12 transform + 1 kind
        let mut buf = Vec::with_capacity(n * 13);
        for i in 0..n {
            let site = s.site(i);
            let x = site.pos[0];
            let z = site.pos[1];
            buf.extend_from_slice(&[
                1.0, 0.0, 0.0, x,
                0.0, 1.0, 0.0, 3.0,
                0.0, 0.0, 1.0, z,
                site.kind as f32,
            ]);
        }
        PackedFloat32Array::from(buf.as_slice())
    }
    #[func]
    fn get_site_count(&self) -> u32 {
        self.sim.as_ref().map(|s| s.site_count()).unwrap_or(0)
    }
    #[func]
    fn get_terrain_revision(&self) -> u32 {
        self.sim.as_ref().map(|s| s.terrain.revision).unwrap_or(0)
    }
    #[func]
    fn get_roads_revision(&self) -> u32 {
        self.sim.as_ref().map(|s| s.roads.revision).unwrap_or(0)
    }
}
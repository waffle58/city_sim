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
    base: Base<Node>,
}

#[godot_api]
impl INode for CityBridge {
    fn init(base: Base<Node>) -> Self {
        Self { sim: None, accumulator: 0.0, base }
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
            }
            Err(e) => godot_error!("bridge: load failed: {}", e),
        }
    }

    #[func]
    fn tick(&mut self, delta: f64) -> bool {
        let Some(sim) = self.sim.as_mut() else { return false; };
        self.accumulator += delta;

        let tick_len = 1.0 / sim::TICKS_PER_SECOND;
        let mut caught_up = 0;
        let mut ticked = false;

        while self.accumulator >= tick_len && caught_up < 5 {
            sim.tick();
            self.accumulator -= tick_len;
            caught_up += 1;
            ticked = true;
        }

        if self.accumulator > tick_len * 10.0 {
            self.accumulator = 0.0;
        }

        ticked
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
            // row-major 3x4 transform: identity basis, origin (x, 0.5, y)
            buf.extend_from_slice(&[
                1.0, 0.0, 0.0, p[0],
                0.0, 1.0, 0.0, 0.5,
                0.0, 0.0, 1.0, p[1],
            ]);
        }
        PackedFloat32Array::from(buf.as_slice())
    }
}
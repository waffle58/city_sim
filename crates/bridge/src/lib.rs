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
            let pos = s.civ_pos_at(i);
            let oy = s.terrain.height_at(pos[0], pos[1]) + 0.5;
            buf.extend_from_slice(&[
                1.0, 0.0, 0.0, pos[0],
                0.0, 1.0, 0.0, oy,
                0.0, 0.0, 1.0, pos[1],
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
    #[func]
    fn add_road_node(&mut self, x: f32, y: f32) -> i32 {
        let Some(sim) = self.sim.as_mut() else { return -1; };
        sim.add_road_node([x, y]) as i32
    }

    #[func]
    fn add_road_segment(&mut self, a: i32, b: i32) -> i32 {
        if a < 0 || b < 0 { return -1; }
        let Some(sim) = self.sim.as_mut() else { return -1; };
        match sim.add_road_segment(a as u32, b as u32, 0) {
            Ok(id) => id as i32,
            Err(e) => {
                godot_warn!("add_road_segment failed: {}", e);
                -1
            }
        }
    }

    #[func]
    fn add_road_segment_curved(
        &mut self,
        a: i32, b: i32,
        ctrl_a_x: f32, ctrl_a_y: f32,
        ctrl_b_x: f32, ctrl_b_y: f32,
    ) -> i32 {
        if a < 0 || b < 0 { return -1; }
        let Some(sim) = self.sim.as_mut() else { return -1; };
        match sim.add_road_segment_curved(
            a as u32, b as u32, 0,
            [ctrl_a_x, ctrl_a_y], [ctrl_b_x, ctrl_b_y],
        ) {
            Ok(id) => id as i32,
            Err(e) => {
                godot_warn!("add_road_segment_curved failed: {}", e);
                -1
            }
        }
    }

    #[func]
    fn get_road_node_count(&self) -> u32 {
        self.sim.as_ref().map(|s| s.roads.nodes.len() as u32).unwrap_or(0)
    }

    #[func]
    fn get_road_segment_count(&self) -> u32 {
        self.sim.as_ref().map(|s| s.roads.segments.len() as u32).unwrap_or(0)
    }

    /// 3 floats per node: x, y, id. For debug rendering / picking.
    /// id as f32 is exact up to 16M — more than enough.
    #[func]
    fn get_road_nodes_buffer(&self) -> PackedFloat32Array {
        let Some(s) = &self.sim else { return PackedFloat32Array::new(); };
        let mut buf = Vec::with_capacity(s.roads.nodes.len() * 3);
        for n in &s.roads.nodes {
            buf.extend_from_slice(&[n.pos[0], n.pos[1], n.id as f32]);
        }
        PackedFloat32Array::from(buf.as_slice())
    }
    #[func]
    fn get_road_segments_buffer(&self) -> VarDictionary {
        let Some(sim) = &self.sim else { return VarDictionary::new(); };
        let terrain = &sim.terrain;
        let roads = &sim.roads;

        let mut positions: Vec<Vector3> = Vec::new();
        let mut normals: Vec<Vector3> = Vec::new();
        let mut uvs: Vec<Vector2> = Vec::new();
        let mut indices: Vec<i32> = Vec::new();

        const STEP: f32 = 2.0;
        const OFFSET_Y: f32 = 0.05;

        for seg in &roads.segments {
            let rt = &roads.types[seg.road_type as usize];
            let half_width = rt.width * 0.5;
            let length = seg.length;
            if length <= 0.0 { continue; }

            let n = ((length / STEP).ceil() as i32).max(1) as usize;
            let base_vertex = positions.len() as i32;

            for i in 0..=n {
                let d = length * (i as f32) / (n as f32);
                let (center, tangent) = roads.centerline_at(seg.id, d);
                let left = [-tangent[1], tangent[0]];
                let h = roads.height_at_distance(seg.id, d, terrain) + OFFSET_Y;

                let lx = center[0] + left[0] * half_width;
                let lz = center[1] + left[1] * half_width;
                let rx = center[0] - left[0] * half_width;
                let rz = center[1] - left[1] * half_width;

                positions.push(Vector3::new(lx, h, lz));
                normals.push(Vector3::new(0.0, 1.0, 0.0));
                uvs.push(Vector2::new(d, 0.0));

                positions.push(Vector3::new(rx, h, rz));
                normals.push(Vector3::new(0.0, 1.0, 0.0));
                uvs.push(Vector2::new(d, 1.0));
            }

            for i in 0..n {
                let a = base_vertex + (i as i32) * 2;
                let b = a + 1;
                let c = a + 2;
                let d_idx = a + 3;
                indices.extend_from_slice(&[a, c, b, b, c, d_idx]);
            }
        }

        let mut out = VarDictionary::new();
        out.set("positions", &PackedVector3Array::from(positions.as_slice()));
        out.set("normals",   &PackedVector3Array::from(normals.as_slice()));
        out.set("uvs",       &PackedVector2Array::from(uvs.as_slice()));
        out.set("indices",   &PackedInt32Array::from(indices.as_slice()));
        out
    }
    #[func]
    fn get_terrain_chunk_count(&self) -> Vector2i {
        match &self.sim {
            Some(s) => Vector2i::new(
                s.terrain.chunks_x() as i32,
                s.terrain.chunks_y() as i32,
            ),
            None => Vector2i::new(0, 0),
        }
    }
    #[func]
    fn get_terrain_chunk(&self, cx: i32, cy: i32) -> VarDictionary {
        let Some(s) = &self.sim else {
            return VarDictionary::new();
        };
        if cx < 0 || cy < 0
            || (cx as u32) >= s.terrain.chunks_x()
            || (cy as u32) >= s.terrain.chunks_y()
        {
            return VarDictionary::new();
        }
        let m = s.terrain.chunk_mesh(cx as u32, cy as u32);

        let positions: Vec<Vector3> = m.positions.iter()
            .map(|p| Vector3::new(p[0], p[1], p[2]))
            .collect();
        let normals: Vec<Vector3> = m.normals.iter()
            .map(|n| Vector3::new(n[0], n[1], n[2]))
            .collect();
        let uvs: Vec<Vector2> = m.uvs.iter()
            .map(|u| Vector2::new(u[0], u[1]))
            .collect();

        let mut out = VarDictionary::new();
        out.set("positions", &PackedVector3Array::from(positions.as_slice()));
        out.set("normals",   &PackedVector3Array::from(normals.as_slice()));
        out.set("uvs",       &PackedVector2Array::from(uvs.as_slice()));
        out.set("indices",   &PackedInt32Array::from(m.indices.as_slice()));
        out
    }

    #[func]
    fn get_terrain_height(&self, x: f32, z: f32) -> f32 {
        self.sim.as_ref()
            .map(|s| s.terrain.height_at(x, z))
            .unwrap_or(0.0)
    }
    #[func]
    fn spawn_civs(&mut self, n: i32) -> i32 {
        if n <= 0 { return 0; }
        let Some(sim) = self.sim.as_mut() else { return 0; };
        let mut added = 0;
        for _ in 0..n {
            if sim.spawn_civ(false).is_none() {
                break;
            }
            added += 1;
        }
        added
    }

    #[func]
    fn get_civ_count(&self) -> i32 {
        self.sim.as_ref().map(|s| s.civ_count() as i32).unwrap_or(0)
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

    #[func]
    fn get_loaded_path(&self) -> String {
        self.loaded_path.clone().unwrap_or_default()
    }
}
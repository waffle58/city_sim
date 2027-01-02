//! Terrain editing and queries.

use godot::prelude::*;

use crate::CityBridge;

#[godot_api(secondary)]
impl CityBridge {
    #[func]
    fn get_terrain_revision(&self) -> u32 {
        self.sim.as_ref().map(|s| s.terrain.revision).unwrap_or(0)
    }

    #[func]
    fn get_terrain_cell_size(&self) -> f32 {
        self.sim.as_ref().map_or(0.0, |s| s.terrain.cell_size)
    }

    /// [min_x, min_z, max_x, max_z] of the buildable area.
    #[func]
    fn get_terrain_extent(&self) -> Vector4 {
        self.sim.as_ref().map_or(Vector4::ZERO, |s| {
            let e = s.terrain.extent();
            Vector4::new(e[0], e[1], e[2], e[3])
        })
    }

    /// [min_x, min_z, max_x, max_z] of everything drawn.
    #[func]
    fn get_terrain_world_extent(&self) -> Vector4 {
        self.sim.as_ref().map_or(Vector4::ZERO, |s| {
            let e = s.terrain.world_extent();
            Vector4::new(e[0], e[1], e[2], e[3])
        })
    }

    /// Water surface height in metres, or -1 for a dry world.
    #[func]
    fn get_terrain_water_level(&self) -> f32 {
        self.sim
            .as_ref()
            .and_then(|s| s.terrain.map())
            .and_then(|map| map.sea_level)
            .unwrap_or(-1.0)
    }

    /// The sea's surface over a spot, NaN where the sea does not reach.
    #[func]
    fn get_sea_surface(&self, x: f32, z: f32) -> f32 {
        let terrain = self.sim.as_ref().map(|s| &s.terrain);
        terrain.and_then(|terrain| terrain.sea_surface(x, z)).unwrap_or(f32::NAN)
    }

    /// Whether a road within `radius` metres keeps the ground under it, so that
    /// a brush cannot dig through there.
    #[func]
    fn road_holds_ground(&self, x: f32, z: f32, radius: f32) -> bool {
        self.sim.as_ref().is_some_and(|sim| sim.road_holds_ground([x, z], radius))
    }

    #[func]
    fn raycast_terrain(
        &self,
        origin_x: f32,
        origin_y: f32,
        origin_z: f32,
        dir_x: f32,
        dir_y: f32,
        dir_z: f32,
        max_distance: f32,
    ) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        let Some(hit) = sim.terrain.raycast_surface(
            [origin_x, origin_y, origin_z],
            [dir_x, dir_y, dir_z],
            max_distance,
        ) else {
            return VarDictionary::new();
        };
        let mut out = VarDictionary::new();
        out.set("x", hit[0]);
        out.set("y", hit[1]);
        out.set("z", hit[2]);
        out
    }

    #[func]
    fn get_terrain_height(&self, x: f32, z: f32) -> f32 {
        if !queryable_spot(x, z) {
            return 0.0;
        }
        self.sim
            .as_ref()
            .map(|s| s.terrain.height_at_world(x, z))
            .unwrap_or(0.0)
    }

    #[func]
    fn get_terrain_slope_degrees(&self, x: f32, z: f32) -> f32 {
        self.sim
            .as_ref()
            .and_then(|s| s.terrain.slope_degrees_at(x, z))
            .unwrap_or(-1.0)
    }

    #[func]
    fn get_terrain_contour_lines(
        &self,
        interval_m: f32,
        center_x: f32,
        center_z: f32,
    ) -> PackedVector3Array {
        let Some(sim) = &self.sim else {
            return PackedVector3Array::new();
        };
        let lines: Vec<Vector3> = sim
            .terrain
            .contour_segments(interval_m, 128, [center_x, center_z])
            .iter()
            .map(|point| Vector3::new(point[0], point[1], point[2]))
            .collect();
        PackedVector3Array::from(lines.as_slice())
    }

    #[func]
    fn apply_terrain_brush_sweep(
        &mut self,
        stroke_id: i64,
        start_x: f32,
        start_z: f32,
        end_x: f32,
        end_z: f32,
        radius_m: f32,
        strength: f32,
        mode: i32,
        target_height_m: f32,
    ) -> i32 {
        if stroke_id < 0 {
            godot_error!("apply_terrain_brush_sweep: stroke id must be non-negative");
            return -1;
        }
        if self.terrain_stroke_id != Some(stroke_id) {
            godot_error!("apply_terrain_brush_sweep: begin the matching terrain stroke first");
            return -1;
        }
        let mode = match mode {
            0 => sim::TerrainBrushMode::Raise,
            1 => sim::TerrainBrushMode::Lower,
            2 => sim::TerrainBrushMode::Smooth,
            3 => sim::TerrainBrushMode::Flatten,
            4 => sim::TerrainBrushMode::Level,
            _ => {
                godot_error!("apply_terrain_brush_sweep: unsupported brush mode {mode}");
                return -1;
            }
        };
        let Some(sim) = self.sim.as_mut() else {
            godot_error!("apply_terrain_brush_sweep: no sim loaded");
            return -1;
        };
        sim.terrain.apply_brush_sweep(
            sim::EditSource::PlayerBrush(stroke_id as u64),
            [start_x, start_z],
            [end_x, end_z],
            radius_m,
            strength,
            mode,
            target_height_m,
        ) as i32
    }

    #[func]
    fn begin_terrain_stroke(&mut self, stroke_id: i64) -> bool {
        if stroke_id < 0 || self.sim.is_none() || self.terrain_stroke_id.is_some() {
            return false;
        }
        let _ = self.current_road_mesh_revision();
        self.terrain_stroke_id = Some(stroke_id);
        true
    }

    #[func]
    fn finish_terrain_stroke(&mut self, stroke_id: i64) -> bool {
        if self.terrain_stroke_id != Some(stroke_id) {
            return false;
        }
        self.terrain_stroke_id = None;
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        if sim
            .terrain
            .edits
            .iter()
            .any(|batch| batch.source == sim::EditSource::PlayerBrush(stroke_id as u64))
        {
            sim.sync_roads_terrain();
        }
        let _ = self.current_road_mesh_revision();
        true
    }

    #[func]
    fn undo_terrain_stroke(&mut self, stroke_id: i64) -> bool {
        if stroke_id < 0 {
            godot_error!("undo_terrain_stroke: stroke id must be non-negative");
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            godot_error!("undo_terrain_stroke: no sim loaded");
            return false;
        };
        if self.terrain_stroke_id == Some(stroke_id) {
            self.terrain_stroke_id = None;
        }
        let revision = sim.terrain.revision;
        sim.terrain
            .revert_source(sim::EditSource::PlayerBrush(stroke_id as u64));
        let changed = sim.terrain.revision != revision;
        if changed {
            sim.sync_roads_terrain();
        }
        changed
    }
}

/// False for infinite, NaN or absurdly distant coordinates, which the terrain
/// cannot answer (docs/CRASH_2027-01-01.md).
fn queryable_spot(x: f32, z: f32) -> bool {
    const LIMIT: f32 = 1.0e7;
    x.abs() < LIMIT && z.abs() < LIMIT
}

#[cfg(test)]
mod tests {
    use super::queryable_spot;

    #[test]
    fn rejects_spots_the_terrain_cannot_answer() {
        assert!(queryable_spot(0.0, -12_000.0));
        for bad in [f32::INFINITY, f32::NEG_INFINITY, f32::NAN, 1.0e30] {
            assert!(!queryable_spot(bad, 0.0));
            assert!(!queryable_spot(0.0, bad));
        }
    }
}

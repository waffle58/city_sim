//! Rivers, creeks and canals the player draws.

use godot::prelude::*;
use sim::flow::WaterKind;
use sim::rivers::{RiverPlan, RiverProblem};

use crate::CityBridge;

/// Name of the water at one end of a river, "" for dry land.
fn water_name(kind: Option<WaterKind>) -> &'static str {
    match kind {
        None => "",
        Some(WaterKind::Sea) => "sea",
        Some(WaterKind::Lake | WaterKind::PlayerLake(_)) => "lake",
        Some(WaterKind::River) => "river",
        Some(WaterKind::Stream) => "stream",
    }
}

impl CityBridge {
    fn plan_river(
        &self,
        path: &PackedVector2Array,
        width: f32,
        depth: f32,
    ) -> Result<RiverPlan, RiverProblem> {
        let sim = self.sim.as_ref().ok_or(RiverProblem {
            reason: "No city is open.",
            at: [0.0, 0.0],
        })?;
        let path: Vec<[f32; 2]> = path.as_slice().iter().map(|p| [p.x, p.y]).collect();
        let plan = sim.terrain.plan_river(&path, width, depth)?;
        match plan.blocking_road(&sim.roads, &sim.terrain) {
            Some(problem) => Err(problem),
            None => Ok(plan),
        }
    }
}

#[godot_api(secondary)]
impl CityBridge {
    /// The river a path of (x, z) points would give: {ok, reason, at: Vector2,
    /// course: PackedVector3Array running downstream, length_m, fall_m, cut_m,
    /// levee_m, source, mouth}. The ends are "sea", "lake", "river", "stream" or
    /// "" on dry land. Only `ok`, `reason` and the place `at` on failure.
    #[func]
    fn preview_river(&self, path: PackedVector2Array, width: f32, depth: f32) -> VarDictionary {
        let mut out = VarDictionary::new();
        match self.plan_river(&path, width, depth) {
            Err(problem) => {
                out.set("ok", false);
                out.set("reason", problem.reason);
                out.set("at", Vector2::new(problem.at[0], problem.at[1]));
            }
            Ok(plan) => {
                let points = plan.river.points.iter();
                let course: Vec<Vector3> =
                    points.map(|p| Vector3::new(p.x, p.surface_y, p.z)).collect();
                out.set("ok", true);
                out.set("reason", "");
                out.set("course", &PackedVector3Array::from(course.as_slice()));
                out.set("length_m", plan.length);
                out.set("fall_m", plan.fall);
                out.set("cut_m", plan.deepest_cut);
                out.set("levee_m", plan.highest_levee);
                out.set("source", water_name(plan.starts_in));
                out.set("mouth", water_name(plan.ends_in));
            }
        }
        out
    }

    /// Digs the river and returns its id, or -1 when `preview_river` would fail.
    /// Undo passes the `id` the river had, a new river -1.
    #[func]
    fn create_river(&mut self, path: PackedVector2Array, width: f32, depth: f32, id: i64) -> i64 {
        if self.terrain_stroke_id.is_some() {
            return -1;
        }
        let Ok(plan) = self.plan_river(&path, width, depth) else {
            return -1;
        };
        let Some(sim) = self.sim.as_mut() else {
            return -1;
        };
        let id = sim.terrain.create_river(plan, u32::try_from(id).ok());
        sim.sync_roads_terrain();
        i64::from(id)
    }

    /// Fills the bed again.
    #[func]
    fn remove_river(&mut self, id: i64) -> bool {
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        let removed = u32::try_from(id).is_ok_and(|id| sim.terrain.remove_river(id).is_some());
        if removed {
            sim.sync_roads_terrain();
        }
        removed
    }

    /// Id of the player's river within `slack` metres of a spot, or -1.
    #[func]
    fn get_river_at(&self, x: f32, z: f32, slack: f32) -> i64 {
        self.sim
            .as_ref()
            .and_then(|sim| sim.terrain.player_river_at(x, z, slack))
            .map_or(-1, |river| i64::from(river.id))
    }

    /// {path, width, depth, course} of one of the player's rivers, {} without it.
    #[func]
    fn get_river(&self, id: i64) -> VarDictionary {
        let mut out = VarDictionary::new();
        let rivers = self.sim.as_ref().map(|sim| &sim.terrain.rivers.list);
        let river = rivers.and_then(|list| list.iter().find(|river| i64::from(river.id) == id));
        if let Some(river) = river {
            let path: Vec<Vector2> = river.path.iter().map(|p| Vector2::new(p[0], p[1])).collect();
            let course: Vec<Vector3> = (river.points.iter())
                .map(|p| Vector3::new(p.x, p.surface_y, p.z))
                .collect();
            out.set("path", &PackedVector2Array::from(path.as_slice()));
            out.set("width", river.width);
            out.set("depth", river.depth);
            out.set("course", &PackedVector3Array::from(course.as_slice()));
        }
        out
    }
}

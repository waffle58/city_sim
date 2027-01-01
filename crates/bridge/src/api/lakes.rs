//! Lakes the player makes, and where water flows.

use godot::prelude::*;
use sim::flow::WaterKind;
use sim::lakes::{Hollow, LakeShape};

use crate::CityBridge;

/// The hollow last asked about, good until the ground changes.
pub struct ProbedHollow {
    terrain_id: u64,
    revision: u32,
    spot: [f32; 2],
    hollow: Hollow,
}

fn failed(reason: &str) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set("ok", false);
    out.set("reason", reason);
    out
}

fn describe(out: &mut VarDictionary, shape: &LakeShape) {
    out.set("surface_y", shape.lake.surface_y);
    out.set("area_m2", shape.area_m2);
    out.set("depth_m", shape.lake.max_depth);
}

impl CityBridge {
    /// The hollow around a spot, searched only when the spot or ground is new.
    fn hollow_at(&mut self, x: f32, z: f32) -> Option<&Hollow> {
        let terrain = &self.sim.as_ref()?.terrain;
        let (terrain_id, revision) = (terrain.instance_id(), terrain.revision);
        let known = self.probed_hollow.as_ref().is_some_and(|probed| {
            probed.terrain_id == terrain_id
                && probed.revision == revision
                && probed.spot == [x, z]
        });
        if !known {
            self.probed_hollow = Some(ProbedHollow {
                terrain_id,
                revision,
                spot: [x, z],
                hollow: Hollow::around(terrain, [x, z]),
            });
        }
        self.probed_hollow.as_ref().map(|probed| &probed.hollow)
    }

    fn plan_lake(&mut self, x: f32, z: f32, surface_y: f32) -> Result<LakeShape, &'static str> {
        const NO_CITY: &str = "No city is open.";
        let problem = self.sim.as_ref().ok_or(NO_CITY)?;
        if let Some(problem) = problem.terrain.lake_spot_problem(x, z) {
            return Err(problem);
        }
        self.hollow_at(x, z).ok_or(NO_CITY)?;
        let (Some(sim), Some(probed)) = (&self.sim, &self.probed_hollow) else {
            return Err(NO_CITY);
        };
        sim.terrain.plan_lake(&probed.hollow, surface_y)
    }
}

#[godot_api(secondary)]
impl CityBridge {
    /// What a lake could be at a spot: {ok, reason, ground_y, max_y, area_m2,
    /// depth_m}, the sizes for the highest level. Only `ok` and `reason` on failure.
    #[func]
    fn probe_lake(&mut self, x: f32, z: f32) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return failed("No city is open.");
        };
        if let Some(problem) = sim.terrain.lake_spot_problem(x, z) {
            return failed(problem);
        }
        let Some((ground_y, max_y)) = self
            .hollow_at(x, z)
            .map(|hollow| (hollow.ground_y, hollow.max_level()))
        else {
            return failed("No city is open.");
        };
        match self.plan_lake(x, z, max_y) {
            Err(reason) => failed(reason),
            Ok(shape) => {
                let mut out = VarDictionary::new();
                out.set("ok", true);
                out.set("reason", "");
                describe(&mut out, &shape);
                out.set("ground_y", ground_y);
                out.set("max_y", max_y);
                out
            }
        }
    }

    /// The lake at one level: {ok, reason, surface_y, area_m2, depth_m, outline}.
    /// The outline is the outer shore as a closed line of world positions.
    #[func]
    fn preview_lake(&mut self, x: f32, z: f32, surface_y: f32) -> VarDictionary {
        let shape = match self.plan_lake(x, z, surface_y) {
            Ok(shape) => shape,
            Err(reason) => return failed(reason),
        };
        let mut out = VarDictionary::new();
        out.set("ok", true);
        out.set("reason", "");
        describe(&mut out, &shape);
        let y = shape.lake.surface_y;
        let shore = shape.lake.rings.first().map_or(&[][..], Vec::as_slice);
        let closed = shore.iter().chain(shore.first());
        let outline: Vec<Vector3> = closed.map(|p| Vector3::new(p[0], y, p[1])).collect();
        out.set("outline", &PackedVector3Array::from(outline.as_slice()));
        out
    }

    /// The new lake's id, or -1 when `preview_lake` would fail.
    #[func]
    fn create_lake(&mut self, x: f32, z: f32, surface_y: f32) -> i64 {
        if self.plan_lake(x, z, surface_y).is_err() {
            return -1;
        }
        let (Some(sim), Some(probed)) = (self.sim.as_mut(), self.probed_hollow.take()) else {
            return -1;
        };
        sim.terrain
            .create_lake(&probed.hollow, surface_y)
            .map_or(-1, i64::from)
    }

    #[func]
    fn remove_lake(&mut self, id: i64) -> bool {
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        u32::try_from(id).is_ok_and(|id| sim.terrain.remove_lake(id))
    }

    /// Id of the player's lake over a spot, or -1.
    #[func]
    fn get_lake_at(&self, x: f32, z: f32) -> i64 {
        self.sim
            .as_ref()
            .and_then(|sim| sim.terrain.player_lake_at(x, z))
            .map_or(-1, |lake| lake.id as i64)
    }

    /// World y of the player's lake over a spot, NaN where there is none.
    #[func]
    fn get_lake_surface(&self, x: f32, z: f32) -> f32 {
        self.sim
            .as_ref()
            .and_then(|sim| sim.terrain.player_lake_at(x, z))
            .map_or(f32::NAN, |lake| lake.surface_y())
    }

    /// The topmost water over a spot, {} on dry land: {kind: "sea", "lake",
    /// "player_lake", "river" or "stream", direction: Vector2 (x, z), speed in
    /// m/s, rate in m3/s, surface_y, depth, lake_id}.
    #[func]
    fn get_water_flow(&self, x: f32, z: f32) -> VarDictionary {
        let mut out = VarDictionary::new();
        let water = self.sim.as_ref().and_then(|sim| sim.terrain.water_flow(x, z));
        if let Some(water) = water {
            let (kind, lake_id) = match water.kind {
                WaterKind::Sea => ("sea", -1),
                WaterKind::Lake => ("lake", -1),
                WaterKind::PlayerLake(id) => ("player_lake", i64::from(id)),
                WaterKind::River => ("river", -1),
                WaterKind::Stream => ("stream", -1),
            };
            out.set("kind", kind);
            out.set("lake_id", lake_id);
            out.set(
                "direction",
                Vector2::new(water.direction[0], water.direction[1]),
            );
            out.set("speed", water.speed);
            out.set("rate", water.rate);
            out.set("surface_y", water.surface_y);
            out.set("depth", water.depth);
        }
        out
    }
}

pub mod corridors;
mod detail;
pub mod flow;
pub mod forest;
pub mod ground;
pub mod highways;
mod ids;
pub mod lakes;
mod junction;
pub mod landcover;
pub mod mapdata;
pub mod mapimport;
mod names;
mod ocean;
mod pathfinding;
pub mod profiling;
mod random;
pub mod rivers;
mod roads;
mod save;
pub mod sea;
mod sim;
mod terrain;
mod tunables;
mod water;

pub use self::ids::{public_code, CitizenId, HouseholdId, IdKind};
pub use self::junction::{JunctionCorner, LaneConnection, Turn};
pub use self::pathfinding::{find_path, segment_cost};
pub use self::profiling::{drain_profile_samples, ProfileSample, ProfileScope};
pub use self::random::{stable_random, unit_random};
pub use self::roads::{
    CurveType, DeadEnd, ElevationMode, JunctionTriangle, RoadDirection, RoadGrader, RoadNode,
    RoadProfile, RoadSegment, RoadSideCrossSection, Roads,
};
pub use self::sim::{
    RoadSnapshot,
    Civ, DeadCiv, InspectView, PopStats, Sim, EVENT_SPAWN_AT_NODE, EVENT_SPAWN_AT_NODE_END,
};
pub use self::terrain::{
    CellEdit, EditSource, Terrain, TerrainBrushMode, TerrainEditBatch, TerrainSaveData,
    TerrainSource,
};
pub use self::tunables::Tunables;

pub const TICKS_PER_SECOND: f64 = 20.0;
/// Horizontal distance between terrain samples in world metres.
pub const TERRAIN_CELL_SIZE: f32 = 2.0;
pub const TERRAIN_CELLS: u32 = 512;
/// World metres represented by one raw terrain height unit.
pub const HEIGHT_UNIT: f32 = 0.05;
pub const TERRAIN_CHUNK_CELLS: u32 = 16;
/// Elevation of untouched ground in a new world, leaving room to dig below it.
pub const GROUND_LEVEL_M: f32 = 500.0;
pub const TERRAIN_GROUND_LEVEL: u16 = (GROUND_LEVEL_M / HEIGHT_UNIT) as u16;

#[cfg(test)]
mod tests {
    fn events_sim(seed: u64) -> Sim {
        let t = Tunables {
            sim_events_enabled: 1,
            ..Tunables::default()
        };
        Sim::new_with_tunables(seed, t)
    }
    use super::*;

    #[test]
    fn same_seed_same_citizens() {
        let mut a = events_sim(7);
        let mut b = events_sim(7);
        for _ in 0..500 {
            a.tick();
            b.tick();
        }
        assert_eq!(a.civ_ids, b.civ_ids);
        assert_eq!(a.civ_eq, b.civ_eq);
        assert_eq!(a.dead_civ_ids, b.dead_civ_ids);
        assert_eq!(a.food, b.food);
    }

    #[test]
    fn food_limits_growth() {
        let mut s = events_sim(7);
        for _ in 0..10_000 {
            s.tick();
        }
        assert!(s.food <= 0, "food should be exhausted, got {}", s.food);
        assert!(s.civs() <= 20, "grew past food budget: {}", s.civs());
    }

    #[test]
    fn adding_food_enables_more_growth() {
        let mut s = events_sim(7);
        for _ in 0..2000 {
            s.tick();
        }
        let before = s.civs();
        s.add_food(10_000);
        for _ in 0..2000 {
            s.tick();
        }
        assert!(s.civs() >= before, "population shrank unexpectedly");
        assert!(
            s.civs() + s.dead_civs() > before || s.civs() > before,
            "no new citizens appeared after adding food"
        );
    }
    #[test]
    fn route_is_assigned_when_near_roads() {
        use crate::tunables::Tunables;
        let t = Tunables {
            sim_events_enabled: 1,
            ..Tunables::default()
        };
        let mut sim = Sim::new_with_tunables(7, t);
        let n0 = sim.add_road_node([0.0, 0.0]);
        let n1 = sim.add_road_node([50.0, 0.0]);
        sim.add_road_segment(n0, n1, 0).unwrap();
        sim.spawn_civ(false);
        let idx = sim.civ_ids.len() - 1;
        sim.civ_pos[idx] = [5.0, 0.0];
        sim.civ_target[idx] = [45.0, 0.0];
        sim.assign_route(idx);
        assert!(!sim.civ_route[idx].positions.is_empty(), "route assigned");
        assert!(sim.civ_route[idx].positions.len() >= 2);
        // Tick a bit, invariants hold
        for _ in 0..200 {
            sim.tick();
        }
        sim.check_invariants();
    }
    #[test]
    fn columns_stay_aligned_through_deaths_and_couples() {
        let mut s = events_sim(7);
        s.add_food(10_000);
        for t in 0..10_000 {
            s.tick();
            if t % 250 == 0 {
                s.check_invariants();
            }
        }
        s.check_invariants();
        assert!(
            s.dead_civs() > 0,
            "test needs at least one death to mean anything"
        );
    }

    #[test]
    fn death_moves_to_dead_columns() {
        let mut s = events_sim(7);
        s.add_food(10_000);
        for _ in 0..2000 {
            s.tick();
        }
        assert!(s.dead_civs() > 0, "no deaths fired in 2000 ticks");
        let alive: std::collections::HashSet<_> = s.civ_ids.iter().copied().collect();
        for &id in &s.dead_civ_ids {
            assert!(!alive.contains(&id), "id {} is both alive and dead", id);
        }
    }

    #[test]
    fn save_load_preserves_everything() {
        let mut a = events_sim(7);
        a.add_food(10_000);
        a.set_cap(100);
        for _ in 0..2000 {
            a.tick();
        }
        assert!(a.dead_civs() > 0, "test needs at least one death");
        a.terrain.apply_edit(
            EditSource::PlayerBrush(99),
            &[(20, 30, 200.0), (21, 30, 180.0)],
        );

        let path = std::env::temp_dir().join("city_sim_test_save");
        let _ = std::fs::remove_dir_all(&path);
        let path = path.to_str().unwrap();
        a.save(path).unwrap();

        let mut b = Sim::load(path).unwrap();
        assert_eq!(a.food, b.food);
        assert_eq!(a.population_cap, b.population_cap);
        assert_eq!(a.civ_ids, b.civ_ids);
        assert_eq!(a.civ_eq, b.civ_eq);
        assert_eq!(a.dead_civ_ids, b.dead_civ_ids);
        assert_eq!(a.dead_civ_eq, b.dead_civ_eq);
        assert_eq!(a.dead_civ_death_tick, b.dead_civ_death_tick);
        assert_eq!(a.civ_pos, b.civ_pos);
        assert_eq!(a.civ_target, b.civ_target);
        assert_eq!(a.terrain.heights_vec(), b.terrain.heights_vec());
        assert_eq!(a.terrain.edits.len(), b.terrain.edits.len());

        for _ in 0..200 {
            a.tick();
            b.tick();
        }
        assert_eq!(a.civ_eq, b.civ_eq);
        assert_eq!(a.food, b.food);
    }

    #[test]
    fn restoring_roads_undoes_deletes_and_keeps_new_types() {
        let mut s = events_sim(7);
        let a = s.add_road_node([10.0, 10.0]);
        let b = s.add_road_node([90.0, 10.0]);
        let mut profile = s.roads.profiles[0].clone();
        profile.name = "mine".into();
        let custom = s.roads.add_profile(profile).unwrap();
        let seg = s.roads.add_segment(a, b, custom).unwrap();
        let before = s.snapshot_roads();
        let counts = (s.roads.segments.len(), s.roads.nodes.len());

        assert!(s.delete_road_segment(seg));
        s.roads.prune_orphan_nodes();
        s.roads.delete_profile(custom).unwrap();
        let revision = s.roads.geometry_revision;
        s.restore_roads(&before);

        assert_eq!((s.roads.segments.len(), s.roads.nodes.len()), counts);
        assert!(s.roads.profiles.iter().any(|p| p.id == custom && p.name == "mine"));
        assert!(s.roads.geometry_revision > revision);

        let path = std::env::temp_dir().join("city_sim_test_road_save");
        let path = path.to_str().unwrap();
        s.save(path).unwrap();
        let loaded = Sim::load(path).unwrap();
        assert!(loaded.roads.segments.iter().any(|r| r.id == seg && r.profile_id == custom));
        assert!(loaded.roads.profiles.iter().any(|p| p.id == custom && p.name == "mine"));
        let _ = std::fs::remove_dir_all(path);
    }

    #[test]
    fn citizen_codes_are_unique() {
        let s = events_sim(7);
        let mut seen = std::collections::HashSet::new();
        for i in 0..s.civs() as usize {
            assert!(seen.insert(s.civ_id_display(i)));
        }
    }
    #[test]
    fn columns_stay_aligned_after_deaths() {
        let mut s = events_sim(7);
        s.add_food(10_000);
        for _ in 0..2000 {
            s.tick();
        }
        assert!(s.dead_civs() > 0, "test needs at least one death");

        let n = s.civ_ids.len();
        assert_eq!(s.civ_eq.len(), n);
        assert_eq!(s.civ_base_eq.len(), n);
        assert_eq!(s.civ_native_born.len(), n);
        assert_eq!(s.civ_aptitude.len(), n);
        assert_eq!(s.civ_female.len(), n);
        assert_eq!(s.civ_surname_from.len(), n);
        assert_eq!(s.civ_pos.len(), n);
        assert_eq!(s.civ_target.len(), n);
        assert_eq!(s.civ_household.len(), n);

        for i in 0..n {
            let h = s.civ_household[i];
            assert!(
                s.household_members(h).contains(&s.civ_ids[i]),
                "civ {} is not in its own household {}",
                s.civ_ids[i],
                h
            );
        }
    }
}

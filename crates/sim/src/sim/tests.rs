use super::*;

mod road_grade_limit_tests {
    use super::*;

    #[test]
    fn underpasses_are_refused_but_bridging_over_works() {
        let mut sim = Sim::new(1);
        let nodes = [[-100.0, 0.0], [100.0, 0.0], [0.0, -100.0], [0.0, 100.0]]
            .map(|p| sim.add_road_node(p));
        let ground = sim.terrain.height_at(0.0, 0.0);
        sim.add_road_segment_auto(nodes[0], nodes[1], 0).unwrap();
        let low = [ground - 8.0; 2];
        let reason = sim.add_elevated_road(nodes[2], nodes[3], 0, None, low).unwrap_err();
        assert!(reason.contains("lower road first"), "{reason}");
        let high = [ground + 8.0; 2];
        sim.add_elevated_road(nodes[2], nodes[3], 0, None, high).unwrap();
    }

    #[test]
    fn raised_roads_only_join_where_their_heights_meet() {
        let cross = |old: Option<f32>, new: f32| {
            let mut sim = Sim::new(1);
            let nodes = [[-100.0, 0.0], [100.0, 0.0], [0.0, -100.0], [0.0, 100.0]]
                .map(|p| sim.add_road_node(p));
            let ground = sim.terrain.height_at(0.0, 0.0);
            match old {
                Some(lift) => sim.add_elevated_road(nodes[0], nodes[1], 0, None, [ground + lift; 2]),
                None => sim.add_road_segment_auto(nodes[0], nodes[1], 0),
            }
            .unwrap();
            sim.add_elevated_road(nodes[2], nodes[3], 0, None, [ground + new; 2])
                .map(|built| built.len())
        };
        for (old, new) in [(2.0, 4.0), (2.0, 6.0), (6.0, 2.0)] {
            let reason = cross(Some(old), new).unwrap_err();
            assert!(reason.contains("raise the road"), "{old} under {new}: {reason}");
        }
        assert_eq!(cross(Some(4.0), 4.0), Ok(2), "level roads join");
        assert_eq!(cross(Some(2.0), 8.0), Ok(1), "a high road passes over");
        assert_eq!(cross(None, 2.0), Ok(2), "a ground road ramps up to a raised one");
    }

    /// A deck `lift` metres up along x, then a ground road across it with the
    /// given run on each side. Returns the refusal, if any, and the steepest
    /// metre of the built road.
    fn ground_road_across_a_deck(lift: f32, runs: [f32; 2], profile: u32) -> (Option<String>, f32) {
        let mut sim = Sim::new(1);
        let (from, to) = ([0.0, -runs[0]], [0.0, runs[1]]);
        let nodes = [[-100.0, 0.0], [100.0, 0.0], from, to].map(|p| sim.add_road_node(p));
        let ground = sim.terrain.height_at(0.0, 0.0);
        sim.add_elevated_road(nodes[0], nodes[1], 0, None, [ground + lift; 2])
            .unwrap();
        let reason = sim.road_refusal(from, to, profile, None, None);
        let built = sim.add_road_segment_auto(nodes[2], nodes[3], profile).unwrap();
        let steepest = built
            .iter()
            .flat_map(|&id| {
                let line = sim.roads.profile(id, &sim.terrain, 1.0);
                line.windows(2)
                    .map(|w| (w[1].1 - w[0].1).abs() / (w[1].0 - w[0].0))
                    .collect::<Vec<_>>()
            })
            .fold(0.0, f32::max);
        (reason, steepest)
    }

    #[test]
    fn ground_roads_need_room_to_climb_to_a_raised_one() {
        for runs in [[10.0, 100.0], [100.0, 10.0], [25.0, 25.0]] {
            let (reason, _) = ground_road_across_a_deck(4.0, runs, 0);
            let reason = reason.unwrap_or_else(|| panic!("{runs:?} accepted"));
            assert!(reason.contains("Too steep to reach"), "{reason}");
        }
        for (lift, run) in [(4.0, 100.0), (0.2, 15.0), (5.0, 15.0)] {
            let (reason, _) = ground_road_across_a_deck(lift, [run; 2], 0);
            assert_eq!(reason, None, "{lift} m up with {run} m each side");
        }
    }

    #[test]
    fn accepted_ramps_reach_the_raised_road_without_a_step() {
        for profile in 0..Sim::new(1).roads.profiles.len() as u32 {
            for run in (10..100).step_by(3) {
                let (reason, steepest) = ground_road_across_a_deck(3.0, [run as f32; 2], profile);
                assert!(
                    reason.is_some() || steepest < 0.13,
                    "type {profile} with {run} m: grade {steepest}"
                );
            }
        }
    }

    #[test]
    fn a_ramp_may_run_back_along_the_road_it_extends() {
        let mut sim = Sim::new(1);
        let nodes = [[-100.0, 0.0], [100.0, 0.0], [0.0, -100.0], [0.0, -15.0]]
            .map(|p| sim.add_road_node(p));
        let ground = sim.terrain.height_at(0.0, 0.0);
        sim.add_elevated_road(nodes[0], nodes[1], 0, None, [ground + 4.0; 2]).unwrap();
        let refusal = |sim: &Sim| sim.road_refusal([0.0, -15.0], [0.0, 100.0], 0, None, None);
        assert!(refusal(&sim).is_some());
        sim.add_road_segment_auto(nodes[2], nodes[3], 0).unwrap();
        assert_eq!(refusal(&sim), None);
    }

    #[test]
    fn steep_raised_roads_are_refused_by_type() {
        let mut sim = Sim::new(1);
        let (a, b) = (sim.add_road_node([0.0, 0.0]), sim.add_road_node([100.0, 0.0]));
        let highway = sim.roads.profiles.iter().find(|p| p.name == "Highway").unwrap().id;
        let reason = sim.add_elevated_road(a, b, highway, None, [0.0, 12.0]).unwrap_err();
        assert!(reason.contains("Highway"), "{reason}");
        assert!(sim.add_elevated_road(a, b, 0, None, [0.0, f32::NAN]).is_err());
        let ground = sim.terrain.height_at(0.0, 0.0);
        let climb = [ground + 10.0, ground + 22.0];
        sim.add_elevated_road(a, b, 0, None, climb).unwrap();
    }
}

mod road_id_tests {
    use super::*;

    #[test]
    fn terrain_sync_reapplies_road_cuts_without_overwriting_brush_edits() {
        let mut sim = Sim::new(9);
        sim.roads.nodes.clear();
        sim.roads.segments.clear();
        sim.roads.rebuild_adjacency();
        sim.terrain = Terrain::flat(64, 64, 1.0, 0);
        sim.terrain.set_raw(32, 32, 200);
        let a = sim.add_road_node([-20.0, 0.0]);
        let b = sim.add_road_node([20.0, 0.0]);
        let segment = sim.add_road_segment(a, b, 0).unwrap();
        let initial_cut = sim.terrain.raw_at(32, 32);
        assert!(initial_cut < 200.0);

        sim.terrain.apply_edit(
            crate::terrain::EditSource::PlayerBrush(1),
            &[(32, 32, 300.0)],
        );
        sim.sync_roads_terrain();
        assert!(sim.terrain.raw_at(32, 32) < 300.0);
        assert!(sim.delete_road_segment(segment));
        assert_eq!(sim.terrain.raw_at(32, 32), 300.0);
    }

    #[test]
    fn changing_road_profile_invalidates_cached_routes() {
        let mut sim = Sim::new(7);
        sim.spawn_civ(false).unwrap();
        sim.civ_route[0] = CivRoute {
            positions: vec![[0.0, 0.0], [10.0, 0.0]],
            cum_dist: vec![0.0, 10.0],
            progress: 2.0,
        };
        let profile = sim.roads.get_profile(0).unwrap().clone();
        sim.update_road_profile(0, profile).unwrap();
        assert!(sim.civ_route[0].positions.is_empty());

        let a = sim.add_road_node([0.0, 0.0]);
        let b = sim.add_road_node([10.0, 0.0]);
        let segment = sim.add_road_segment(a, b, 0).unwrap();
        sim.civ_route[0] = CivRoute {
            positions: vec![[0.0, 0.0], [10.0, 0.0]],
            cum_dist: vec![0.0, 10.0],
            progress: 2.0,
        };
        assert!(sim.set_road_segment_profile(segment, 1));
        assert!(sim.civ_route[0].positions.is_empty());
    }

    #[test]
    fn spawn_civ_at_node_resolves_persistent_id_after_compaction() {
        let mut sim = Sim::new(1234);

        // Keep node 1 alive while deleting node 0: the default graph only has
        // one segment, and deleting it would orphan and remove both endpoints.
        let retained_node_id = 1;
        let extra_node_id = sim.add_road_node([200.0, 200.0]);
        sim.add_road_segment(retained_node_id, extra_node_id, 0)
            .expect("connect the retained node so orphan cleanup preserves it");

        // Deleting node 0 cascades its original segment. Node 1 remains attached
        // to the extra segment, so the node vector compacts without losing it.
        assert!(sim.delete_road_node(0));
        assert_eq!(sim.roads.nodes.len(), 2);
        assert_eq!(sim.roads.nodes[0].id, retained_node_id);

        let node_id = sim.add_road_node([321.0, -123.0]);
        assert_eq!(node_id, 3);
        assert_eq!(sim.roads.nodes[2].id, node_id);

        let civ_id = sim
            .spawn_civ_at_node(node_id, false)
            .expect("valid persistent node ID");
        let civ_idx = sim.row_of(civ_id).unwrap();
        assert_eq!(sim.civ_pos[civ_idx], [321.0, -123.0]);
        assert_eq!(sim.civ_target[civ_idx], [321.0, -123.0]);
    }

    #[test]
    fn routes_never_take_a_shorter_parallel_road_against_its_direction() {
        let mut sim = Sim::new(11);
        let a = sim.add_road_node([500.0, 500.0]);
        let b = sim.add_road_node([600.0, 500.0]);
        let mut one_way = sim.roads.get_profile(0).unwrap().clone();
        one_way.name = "One way".into();
        one_way.direction = crate::roads::RoadDirection::OneWayAToB;
        one_way.left_lanes = Some(0);
        one_way.right_lanes = Some(1);
        one_way.lanes = 1;
        let one_way = sim.roads.add_profile(one_way).unwrap();
        let direct = sim.roads.add_segment(a, b, one_way).unwrap();
        let detour = sim
            .roads
            .add_curved_segment(a, b, 0, [500.0, 600.0], [600.0, 600.0])
            .unwrap();

        assert_eq!(sim.route_segment(a, b), Some(direct));
        assert_eq!(sim.route_segment(b, a), Some(detour));
    }

    #[test]
    fn spawn_civ_at_node_rejects_unknown_id_without_spawning() {
        let mut sim = Sim::new(5678);
        let before = sim.civ_count();

        assert!(sim.spawn_civ_at_node(u32::MAX, false).is_none());
        assert_eq!(sim.civ_count(), before);
    }
}

/// A busy city: births, couples and deaths, with the list of the dead trimmed.
fn busy_city() -> Sim {
    let t = Tunables {
        sim_events_enabled: 1,
        max_dead_retained: 10,
        ..Tunables::default()
    };
    let mut s = Sim::new_with_tunables(7, t);
    s.add_food(1_000_000);
    s.set_cap(400);
    s.spawn_n(200);
    for _ in 0..2000 {
        s.tick();
    }
    assert!(s.total_deaths() > 10, "the dead were never trimmed");
    s
}

fn assert_maps_match(s: &Sim) {
    assert_eq!(s.civ_rows.len(), s.civ_ids.len());
    assert_eq!(s.dead_rows.len(), s.dead_civ_ids.len());
    assert_eq!(s.household_rows.len(), s.household_ids.len());
    for (row, &id) in s.civ_ids.iter().enumerate() {
        assert_eq!(s.row_of(id), Some(row));
    }
    for (row, &id) in s.dead_civ_ids.iter().enumerate() {
        assert_eq!(s.dead_rows.get(id), Some(row));
    }
    for (row, &id) in s.household_ids.iter().enumerate() {
        assert_eq!(s.household_rows.get(id), Some(row));
    }
    s.check_invariants();
}

#[test]
fn id_maps_match_every_column_after_events_and_loading() {
    let s = busy_city();
    assert_maps_match(&s);

    let path = std::env::temp_dir().join(format!("city_sim_id_maps_{}", std::process::id()));
    let dir = path.to_str().unwrap();
    s.save(dir).unwrap();
    let loaded = Sim::load(dir).unwrap();
    let _ = std::fs::remove_dir_all(&path);
    let _ = std::fs::remove_dir_all(format!("{dir}.bak"));
    assert_eq!(loaded.civ_ids, s.civ_ids);
    assert_maps_match(&loaded);
}

#[test]
fn dead_and_unknown_ids_look_up_correctly() {
    let s = busy_city();
    let dead = *s.dead_civ_ids.last().unwrap();
    let view = s.find_by_id(dead).unwrap();
    assert!(!view.alive && view.id == dead);
    assert_eq!(view.death_tick, s.dead_civ_death_tick.last().copied());
    assert_eq!((s.row_of(dead), s.civ_household_of(dead)), (None, None));

    let living = s.civ_ids[s.civ_ids.len() / 2];
    assert!(s.find_by_id(living).is_some_and(|v| v.alive && v.id == living));

    // One that was never given, and one dropped from the list of the dead.
    let forgotten = (0..s.next_civ_id)
        .map(CitizenId)
        .find(|id| !s.civ_ids.contains(id) && !s.dead_civ_ids.contains(id))
        .unwrap();
    for id in [CitizenId(s.next_civ_id), forgotten] {
        assert!(s.find_by_id(id).is_none() && s.row_of(id).is_none());
    }
    assert!(s.household_members(HouseholdId(u32::MAX)).is_empty());
}

mod road_ground_tests {
    use super::*;
    use crate::mapdata::{MapData, MapLayer, MapRoad, RoadClass};

    const LOW: f32 = 90.0;

    /// Lowers a 24 m wide lane from z = -60 to z = 60 and gives the height where
    /// the road along x = 0 crosses it.
    fn dig_across(sim: &mut Sim) -> f32 {
        sim.terrain.apply_brush_sweep(
            crate::EditSource::PlayerBrush(1),
            [0.0, -60.0],
            [0.0, 60.0],
            12.0,
            1.0,
            crate::TerrainBrushMode::Level,
            LOW,
        );
        sim.sync_roads_terrain();
        sim.terrain.height_at(0.0, 0.0)
    }

    #[test]
    fn a_paved_map_road_dams_a_trench_and_says_so() {
        let map = MapData {
            id: 1,
            layers: vec![MapLayer::from_metres([-512.0; 2], 8.0, 129, 129, &[100.0; 129 * 129])],
            roads: vec![MapRoad {
                name: String::new(),
                class: RoadClass::Residential,
                is_bridge: false,
                width: 8.0,
                points: vec![[-300.0, 100.0, 0.0], [300.0, 100.0, 0.0]],
            }],
            ..Default::default()
        };
        let terrain = Terrain::from_map(400, 2.0, std::sync::Arc::new(map));
        let mut sim = Sim::new_world(1, Tunables::default(), terrain);
        assert!(sim.road_holds_ground([50.0, 0.0], 0.0));
        assert!(sim.road_holds_ground([50.0, 20.0], 18.0));
        assert!(!sim.road_holds_ground([50.0, 20.0], 10.0));
        assert!(dig_across(&mut sim) > 99.0, "the road stays");
        assert!((sim.terrain.height_at(0.0, 30.0) - LOW).abs() < 0.1, "the trench beside it does not");
    }

    #[test]
    fn a_city_road_holds_its_ground_and_a_bridge_does_not() {
        for lift in [None, Some(8.0)] {
            let mut sim = Sim::new(1);
            let ends = [[-100.0, 0.0], [100.0, 0.0]].map(|p| sim.add_road_node(p));
            match lift {
                None => sim.add_road_segment_auto(ends[0], ends[1], 0),
                Some(lift) => {
                    let deck = sim.terrain.height_at(0.0, 0.0) + lift;
                    sim.add_elevated_road(ends[0], ends[1], 0, None, [deck; 2])
                }
            }
            .unwrap();
            assert_eq!(sim.road_holds_ground([0.0, 3.0], 0.0), lift.is_none());
            assert!(!sim.road_holds_ground([0.0, 60.0], 10.0));
        }
    }
}

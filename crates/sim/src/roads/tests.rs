use super::*;
use crate::Terrain;

#[test]
fn persistent_ids_survive_compaction_and_rebuild() {
    let mut roads = Roads::default();
    let a = roads.add_node([0.0, 0.0]);
    let b = roads.add_node([10.0, 0.0]);
    let c = roads.add_node([20.0, 0.0]);
    let d = roads.add_node([30.0, 0.0]);
    let first = roads.add_segment(a, b, 0).unwrap();
    let middle = roads.add_segment(b, c, 0).unwrap();
    let last = roads.add_segment(c, d, 0).unwrap();

    assert!(roads.delete_segment(middle));
    assert!(roads.get_segment(first).is_some());
    assert!(roads.get_segment(last).is_some());

    // Simulate stale persisted counters. Rebuilding maps must not reuse
    // IDs already present in the compacted graph.
    let encoded = serde_json::to_string(&roads).unwrap();
    let mut loaded: Roads = serde_json::from_str(&encoded).unwrap();
    loaded.next_node_id = 0;
    loaded.next_segment_id = 0;
    loaded.rebuild_adjacency();

    assert_eq!(loaded.get_segment(first).unwrap().id, first);
    assert_eq!(loaded.get_segment(last).unwrap().id, last);
    let new_node = loaded.add_node([40.0, 0.0]);
    let new_segment = loaded.add_segment(d, new_node, 0).unwrap();
    assert!(new_node > d);
    assert!(new_segment > last);
    assert_eq!(
        loaded
            .nodes
            .iter()
            .map(|n| n.id)
            .collect::<std::collections::HashSet<_>>()
            .len(),
        loaded.nodes.len()
    );
    assert_eq!(
        loaded
            .segments
            .iter()
            .map(|s| s.id)
            .collect::<std::collections::HashSet<_>>()
            .len(),
        loaded.segments.len()
    );
}

#[test]
fn malformed_duplicate_road_ids_are_rejected() {
    let mut roads = Roads::default();
    let a = roads.add_node([0.0, 0.0]);
    let b = roads.add_node([10.0, 0.0]);
    let c = roads.add_node([20.0, 0.0]);
    roads.add_segment(a, b, 0).unwrap();
    roads.add_segment(b, c, 0).unwrap();
    roads.nodes[1].id = roads.nodes[0].id;
    assert!(roads.validate_ids().is_err());
}

#[test]
fn follow_roads_limit_grade_and_request_localized_terrain_cuts() {
    let mut terrain = Terrain::flat(64, 64, 1.0, 0);
    terrain.set_raw(32, 32, 200);
    let mut roads = Roads::default();
    let a = roads.add_node([-20.0, 0.0]);
    let b = roads.add_node([20.0, 0.0]);
    let segment_id = roads.add_segment(a, b, 0).unwrap();

    let heights = roads.profile(segment_id, &terrain, 1.0);
    let max_step = heights
        .windows(2)
        .map(|pair| (pair[1].1 - pair[0].1).abs() / (pair[1].0 - pair[0].0).max(0.001))
        .fold(0.0f32, f32::max);
    assert!(
        max_step <= FOLLOW_ROAD_MAX_GRADE + 0.051,
        "largest sampled grade was {max_step}; profile: {heights:?}"
    );

    let requests_height = |terrain: &Terrain| terrain.raw_at(32, 32);
    let mut grader = RoadGrader::default();
    grader.sync(&roads, &mut terrain);
    assert!(
        requests_height(&terrain) < 200.0,
        "the raised terrain under the road should be cut"
    );

    // A deck above the ground leaves it alone; a fixed road below it cuts.
    roads.segments[0].elevation = ElevationMode::Fixed { a: 20.0, b: 20.0 };
    grader.sync(&roads, &mut terrain);
    assert_eq!(terrain.raw_at(32, 32), 200.0);
    roads.segments[0].elevation = ElevationMode::Fixed { a: 5.0, b: 5.0 };
    grader.sync(&roads, &mut terrain);
    assert!(requests_height(&terrain) < 100.0);
}

#[test]
fn shared_curve_evaluation_and_derivatives_match_endpoints() {
    let curves = vec![
        None,
        Some(CurveType::QuadraticBezier { ctrl: [5.0, 8.0] }),
        Some(CurveType::CubicBezier {
            ctrl_a: [3.0, 9.0],
            ctrl_b: [7.0, -4.0],
        }),
        Some(CurveType::CircularArc { sweep_angle: 1.6 }),
    ];
    let pa = [0.0, 0.0];
    let pb = [10.0, 2.0];
    for curve in curves {
        let start = curve_position(pa, pb, &curve, 0.0);
        let end = curve_position(pa, pb, &curve, 1.0);
        assert!((start[0] - pa[0]).abs() < 1e-6 && (start[1] - pa[1]).abs() < 1e-6);
        assert!((end[0] - pb[0]).abs() < 1e-6 && (end[1] - pb[1]).abs() < 1e-6);
        let tangent = curve_derivative(pa, pb, &curve, 0.0);
        assert!(tangent.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn shared_curve_split_reproduces_original_geometry() {
    let curves = vec![
        None,
        Some(CurveType::QuadraticBezier { ctrl: [5.0, 8.0] }),
        Some(CurveType::CubicBezier {
            ctrl_a: [3.0, 9.0],
            ctrl_b: [7.0, -4.0],
        }),
        Some(CurveType::CircularArc { sweep_angle: 1.6 }),
    ];
    let pa = [0.0, 0.0];
    let pb = [10.0, 2.0];
    let split_t = 0.37;
    for curve in curves {
        let (left, right) = split_curve(pa, pb, &curve, split_t);
        let shared = curve_position(pa, pb, &curve, split_t);
        for i in 0..=20 {
            let local_t = i as f32 / 20.0;
            let original_left = curve_position(pa, pb, &curve, local_t * split_t);
            let subdivided_left = curve_position(pa, shared, &left, local_t);
            let original_right =
                curve_position(pa, pb, &curve, split_t + local_t * (1.0 - split_t));
            let subdivided_right = curve_position(shared, pb, &right, local_t);
            for axis in 0..2 {
                assert!((original_left[axis] - subdivided_left[axis]).abs() < 1e-4);
                assert!((original_right[axis] - subdivided_right[axis]).abs() < 1e-4);
            }
        }
    }
}

#[test]
fn circular_arc_passes_through_control_and_rejects_collinear_points() {
    let through = [50.0f32.sqrt(), 50.0f32.sqrt()];
    let points = Roads::sample_circular_arc([10.0, 0.0], [0.0, 10.0], through, 2).unwrap();
    assert_eq!(points.len(), 3);
    assert!((points[1][0] - through[0]).abs() < 1e-4);
    assert!((points[1][1] - through[1]).abs() < 1e-4);
    assert!(Roads::circular_arc_curve([0.0, 0.0], [5.0, 0.0], [10.0, 0.0]).is_none());
}

#[test]
fn circular_arc_segment_splits_into_two_arcs() {
    let mut roads = Roads::default();
    let start = roads.add_node([10.0, 0.0]);
    let end = roads.add_node([0.0, 10.0]);
    let through = [50.0f32.sqrt(), 50.0f32.sqrt()];
    let segment = roads.add_arc_segment(start, end, 0, through).unwrap();
    let split_distance = roads.get_segment(segment).unwrap().length * 0.5;
    let (split_node, second_segment) = roads.split_segment(segment, split_distance).unwrap();

    assert!(matches!(
        roads.get_segment(segment).unwrap().curve.as_ref(),
        Some(CurveType::CircularArc { .. })
    ));
    assert!(matches!(
        roads.get_segment(second_segment).unwrap().curve.as_ref(),
        Some(CurveType::CircularArc { .. })
    ));
    let split_position = roads.get_node(split_node).unwrap().pos;
    assert!((split_position[0] - through[0]).abs() < 0.02);
    assert!((split_position[1] - through[1]).abs() < 0.02);
}

#[test]
fn circular_arc_auto_intersection_preserves_arc_segments() {
    let mut roads = Roads::default();
    let target_a = roads.add_node([7.0, -5.0]);
    let target_b = roads.add_node([7.0, 15.0]);
    roads.add_segment(target_a, target_b, 0).unwrap();
    let start = roads.add_node([10.0, 0.0]);
    let end = roads.add_node([0.0, 10.0]);
    let through = [50.0f32.sqrt(), 50.0f32.sqrt()];
    let curve = Roads::circular_arc_curve([10.0, 0.0], [0.0, 10.0], through).unwrap();

    let segments = roads
        .add_segment_auto(start, end, 0, Some(curve), ElevationMode::Follow)
        .unwrap();

    assert_eq!(segments.len(), 2);
    assert!(segments.iter().all(|segment| matches!(
        roads.get_segment(*segment).unwrap().curve.as_ref(),
        Some(CurveType::CircularArc { .. })
    )));
    assert!(roads.neighbors(start).len() == 1 && roads.neighbors(end).len() == 1);
}

#[test]
fn circular_arc_survives_road_graph_serialization() {
    let mut roads = Roads::default();
    let start = roads.add_node([10.0, 0.0]);
    let end = roads.add_node([0.0, 10.0]);
    let segment = roads.add_arc_segment(start, end, 0, [7.0, 7.0]).unwrap();
    let expected = roads
        .centerline_at(segment, roads.get_segment(segment).unwrap().length * 0.5)
        .0;

    let encoded = serde_json::to_string(&roads).unwrap();
    let mut loaded: Roads = serde_json::from_str(&encoded).unwrap();
    loaded.rebuild_adjacency();
    let loaded_segment = loaded.get_segment(segment).unwrap();
    assert!(matches!(
        loaded_segment.curve.as_ref(),
        Some(CurveType::CircularArc { .. })
    ));
    let actual = loaded.centerline_at(segment, loaded_segment.length * 0.5).0;
    assert!((actual[0] - expected[0]).abs() < 1e-4);
    assert!((actual[1] - expected[1]).abs() < 1e-4);
}

#[test]
fn circular_arc_control_handle_changes_its_shape() {
    let mut roads = Roads::default();
    let start = roads.add_node([10.0, 0.0]);
    let end = roads.add_node([0.0, 10.0]);
    let segment = roads.add_arc_segment(start, end, 0, [7.0, 7.0]).unwrap();
    let before = roads.segment_curve_controls(segment);
    assert_eq!(before.len(), 1);
    assert!(roads.set_segment_curve_control(segment, 0, [9.0, 3.0]));
    let after = roads.segment_curve_controls(segment);
    assert_eq!(after.len(), 1);
    assert!(before[0][1] > after[0][1]);
    assert!(!roads.set_segment_curve_control(segment, 0, [5.0, 5.0]));
}

#[test]
fn straight_basics() {
    let mut r = Roads::default();
    let a = r.add_node([0.0, 0.0]);
    let b = r.add_node([30.0, 40.0]);
    let s = r.add_segment(a, b, 0).unwrap();
    assert!((r.get_segment(s).unwrap().length - 50.0).abs() < 1e-3);
    assert_eq!(r.neighbors(a), vec![(b, s)]);
    assert_eq!(r.neighbors(b), vec![(a, s)]);
}

#[test]
fn bad_segments_rejected() {
    let mut r = Roads::default();
    let a = r.add_node([0.0, 0.0]);
    let b = r.add_node([10.0, 0.0]);
    assert!(r.add_segment(a, a, 0).is_err());
    assert!(r.add_segment(a, 99, 0).is_err());
    assert!(r.add_segment(a, b, 7).is_err());
    assert!(r.add_segment(a, b, 0).is_ok());
    assert!(r.add_segment(b, a, 0).is_err());
}

#[test]
fn delete_segment_cleans_orphans() {
    let mut r = Roads::default();
    let a = r.add_node([0.0, 0.0]);
    let b = r.add_node([10.0, 0.0]);
    let s = r.add_segment(a, b, 0).unwrap();
    assert_eq!(r.nodes.len(), 2);
    assert!(r.delete_segment(s));
    assert_eq!(r.segments.len(), 0);
    assert_eq!(r.nodes.len(), 0, "both endpoints orphan-cleaned");
}

#[test]
fn delete_segment_keeps_shared_node() {
    let mut r = Roads::default();
    let a = r.add_node([0.0, 0.0]);
    let b = r.add_node([10.0, 0.0]);
    let c = r.add_node([20.0, 0.0]);
    let s1 = r.add_segment(a, b, 0).unwrap();
    let _s2 = r.add_segment(b, c, 0).unwrap();
    assert!(r.delete_segment(s1));
    assert_eq!(r.segments.len(), 1, "s2 remains");
    assert_eq!(r.nodes.len(), 2, "a orphan-cleaned, b+c stay");
    assert!(r.get_node(b).is_some());
    assert!(r.get_node(a).is_none());
}

#[test]
fn delete_node_cascades() {
    let mut r = Roads::default();
    let a = r.add_node([0.0, 0.0]);
    let b = r.add_node([10.0, 0.0]);
    let c = r.add_node([20.0, 0.0]);
    let _s1 = r.add_segment(a, b, 0).unwrap();
    let _s2 = r.add_segment(b, c, 0).unwrap();
    assert!(r.delete_node(b));
    assert_eq!(r.segments.len(), 0);
    assert_eq!(r.nodes.len(), 0, "a, b, c all gone");
}

#[test]
fn move_node_translates_cubic_ctrl() {
    let mut r = Roads::default();
    let a = r.add_node([0.0, 0.0]);
    let b = r.add_node([20.0, 0.0]);
    let s = r
        .add_curved_segment(a, b, 0, [5.0, 10.0], [15.0, 10.0])
        .unwrap();
    assert!(r.move_node(a, [0.0, 5.0]));
    let seg = r.get_segment(s).unwrap();
    match &seg.curve {
        Some(CurveType::CubicBezier { ctrl_a, ctrl_b }) => {
            assert!((ctrl_a[0] - 5.0).abs() < 1e-3);
            assert!(
                (ctrl_a[1] - 15.0).abs() < 1e-3,
                "ctrl_a follows a: {}+10 = 15",
                5.0
            );
            assert!((ctrl_b[0] - 15.0).abs() < 1e-3);
            assert!(
                (ctrl_b[1] - 10.0).abs() < 1e-3,
                "ctrl_b unchanged: {}",
                10.0
            );
        }
        _ => panic!("expected cubic"),
    }
}

#[test]
fn drag_straight_creates_quadratic_through_cursor() {
    let mut r = Roads::default();
    let a = r.add_node([0.0, 0.0]);
    let b = r.add_node([20.0, 0.0]);
    let s = r.add_segment(a, b, 0).unwrap();
    assert!(r.drag_straight_segment_to(s, 0.5, [10.0, 5.0]));
    // Midpoint of new quadratic should be at (10, 5)
    let len = r.get_segment(s).unwrap().length;
    let (mid, _) = r.centerline_at(s, len * 0.5);
    assert!((mid[0] - 10.0).abs() < 0.5);
    assert!((mid[1] - 5.0).abs() < 0.5);

    assert!(matches!(
        r.get_segment(s).unwrap().curve.as_ref(),
        Some(CurveType::QuadraticBezier { .. })
    ));

    // A second update during the same drag must keep working and use the
    // original endpoints rather than compounding the previous curve.
    assert!(r.drag_straight_segment_to(s, 0.5, [10.0, -4.0]));
    let len = r.get_segment(s).unwrap().length;
    let (mid, _) = r.centerline_at(s, len * 0.5);
    assert!((mid[0] - 10.0).abs() < 0.5);
    assert!((mid[1] + 4.0).abs() < 0.5);
}

#[test]
fn multi_road_crossing_uses_one_shared_graph_node() {
    let mut r = Roads::default();
    let h0 = r.add_node([-10.0, 0.0]);
    let h1 = r.add_node([10.0, 0.0]);
    let v0 = r.add_node([0.0, -10.0]);
    let v1 = r.add_node([0.0, 10.0]);
    r.add_segment(h0, h1, 0).unwrap();
    r.add_segment(v0, v1, 0).unwrap();
    let a = r.add_node([-5.0, -5.0]);
    let b = r.add_node([5.0, 5.0]);
    let ids = r
        .add_segment_auto(a, b, 0, None, ElevationMode::Follow)
        .unwrap();
    assert_eq!(ids.len(), 2);
    let junction = r
        .nodes
        .iter()
        .find(|node| node.pos[0].abs() < 0.05 && node.pos[1].abs() < 0.05)
        .expect("one shared intersection node should be created");
    assert_eq!(r.neighbors(junction.id).len(), 6);
}

#[test]
fn shallow_angle_crossing_is_detected() {
    let mut r = Roads::default();
    let a = r.add_node([-1000.0, 0.0]);
    let b = r.add_node([1000.0, 0.0]);
    r.add_segment(a, b, 0).unwrap();
    let c = r.add_node([-1000.0, -0.01]);
    let d = r.add_node([1000.0, 0.01]);
    let (samples, distances, _, _) = bake_segment(r.node_pos(c), r.node_pos(d), &None);
    assert_eq!(r.find_crossings(&samples, &distances).len(), 1);
}

#[test]
fn partial_collinear_overlap_is_rejected_atomically() {
    let mut r = Roads::default();
    let a = r.add_node([0.0, 0.0]);
    let b = r.add_node([20.0, 0.0]);
    r.add_segment(a, b, 0).unwrap();
    let c = r.add_node([10.0, 0.0]);
    let d = r.add_node([30.0, 0.0]);
    let before_nodes = r.nodes.len();
    let before_segments = r.segments.len();
    assert!(r
        .add_segment_auto(c, d, 0, None, ElevationMode::Follow)
        .is_err());
    assert_eq!(r.nodes.len(), before_nodes);
    assert_eq!(r.segments.len(), before_segments);
}

#[test]
fn profile_ids_remain_stable_when_profiles_are_removed() {
    let mut roads = Roads::default();
    let a = roads.add_node([0.0, 0.0]);
    let b = roads.add_node([20.0, 0.0]);
    let custom = RoadProfile {
        id: 0,
        name: "Dirt one-way highway".into(),
        category: "Highway".into(),
        width: 3.0,
        lanes: 1,
        left_lanes: Some(0),
        right_lanes: Some(1),
        direction: RoadDirection::OneWayAToB,
        speed_limit: 2.2352,
        surface: "dirt".into(),
        sidewalk_width: 0.0,
        shoulder_width: 0.0,
        left_sidewalk_width: None,
        right_sidewalk_width: None,
        left_shoulder_width: None,
        right_shoulder_width: None,
        median_width: 0.0,
        terrain_blend_width: 0.0,
        terrain_offset: 0.0,
        center_marking_style: "none".into(),
        center_marking_color: "yellow".into(),
        lane_marking_style: "dashed".into(),
        lane_marking_color: "white".into(),
        edge_marking_color: "white".into(),
        curb_height: 0.15,
        curb_width: 0.15,
    };
    let custom_id = roads.add_profile(custom).unwrap();
    let segment = roads.add_segment(a, b, custom_id).unwrap();
    assert!(roads.delete_profile(1).is_ok());
    assert_eq!(roads.get_segment(segment).unwrap().profile_id, custom_id);
    assert_eq!(
        roads.get_profile(custom_id).unwrap().name,
        "Dirt one-way highway"
    );
    assert!(
        roads.delete_profile(custom_id).is_err(),
        "profiles in use cannot be deleted"
    );
    assert!(roads.validate_ids().is_ok());
}

#[test]
fn updating_profile_preserves_its_id_and_changes_shared_profile_data() {
    let mut roads = Roads::default();
    let a = roads.add_node([0.0, 0.0]);
    let b = roads.add_node([20.0, 0.0]);
    let segment = roads.add_segment(a, b, 0).unwrap();
    let mut edited = roads.get_profile(0).unwrap().clone();
    edited.name = "Narrow gravel lane".into();
    edited.category = "Highway".into();
    edited.width = 6.5;
    edited.lanes = 1;
    edited.surface = "gravel".into();
    roads.update_profile(0, edited).unwrap();
    assert_eq!(roads.get_segment(segment).unwrap().profile_id, 0);
    assert_eq!(roads.get_profile(0).unwrap().width, 6.5);
    assert_eq!(roads.get_profile(0).unwrap().category, "Highway");
}

#[test]
fn legacy_road_type_save_data_normalizes_to_stable_profiles() {
    let legacy = r#"{
            "types":[
                {"name":"Old Street","width":6.0,"lanes":2,"speed":8.0,"texture":"","sidewalk_width":1.5},
                {"name":"Old Avenue","width":12.0,"lanes":4,"speed":14.0,"texture":"asphalt","sidewalk_width":2.0}
            ],
            "nodes":[{"id":0,"pos":[0.0,0.0]},{"id":1,"pos":[10.0,0.0]}],
            "segments":[{"id":0,"a":0,"b":1,"road_type":1,"elevation":"Follow","curve":null,"length":10.0}],
            "next_node_id":2,"next_segment_id":1
        }"#;
    let mut roads: Roads = serde_json::from_str(legacy).unwrap();
    roads.normalize_profiles();
    assert_eq!(roads.profiles[0].id, 0);
    assert_eq!(roads.profiles[1].id, 1);
    assert_eq!(roads.segments[0].profile_id, 1);
    assert_eq!(roads.profiles[0].surface, "asphalt");
    assert!((roads.profiles[0].width - 9.0).abs() < 1e-6);
    assert!((roads.profiles[1].width - 16.0).abs() < 1e-6);
    assert!(roads.validate_ids().is_ok());
    roads.rebuild_adjacency();
    assert_eq!(roads.next_profile_id, 2);
}

#[test]
fn legacy_road_profiles_default_terrain_blend_width() {
    let profile = RoadProfile::default_profiles().remove(0);
    let mut value = serde_json::to_value(profile).unwrap();
    value.as_object_mut().unwrap().remove("terrain_blend_width");
    value.as_object_mut().unwrap().remove("terrain_offset");
    let loaded: RoadProfile = serde_json::from_value(value).unwrap();
    assert_eq!(loaded.terrain_blend_width, 1.5);
    assert_eq!(loaded.terrain_offset, 0.0);
}

#[test]
fn long_straight_segments_are_indexed_along_their_length() {
    let mut roads = Roads::default();
    let a = roads.add_node([-100.0, 0.0]);
    let b = roads.add_node([100.0, 0.0]);
    let existing = roads.add_segment(a, b, 0).unwrap();

    let closest = roads.closest_segment([73.0, 2.0], 5.0).unwrap();
    assert_eq!(closest.0, existing);
    assert!((closest.2[0] - 73.0).abs() < 0.01);
    assert!(closest.2[1].abs() < 0.01);

    let c = roads.add_node([70.0, -30.0]);
    let d = roads.add_node([70.0, 30.0]);
    let ids = roads
        .add_segment_auto(c, d, 0, None, ElevationMode::Follow)
        .unwrap();
    assert_eq!(
        ids.len(),
        2,
        "crossing near the middle of a long straight road must split it"
    );
}

#[test]
fn node_spatial_index_finds_nodes_across_cell_boundaries() {
    let mut roads = Roads::default();
    let near = roads.add_node([31.9, -32.1]);
    roads.add_node([100.0, 100.0]);
    assert_eq!(roads.pick_node([32.2, -31.8], 1.0), Some(near));
}

#[test]
fn endpoint_adjacent_intersection_reuses_existing_node() {
    let mut r = Roads::default();
    let a = r.add_node([0.0, 0.0]);
    let b = r.add_node([20.0, 0.0]);
    r.add_segment(a, b, 0).unwrap();
    let c = r.add_node([0.2, -10.0]);
    let d = r.add_node([0.2, 10.0]);
    let ids = r
        .add_segment_auto(c, d, 0, None, ElevationMode::Follow)
        .unwrap();
    assert_eq!(ids.len(), 2);
    assert_eq!(
        r.neighbors(a).len(),
        3,
        "existing endpoint should connect to the original road and both new road segments"
    );
}

#[test]
fn intersection_dedup_is_per_existing_segment() {
    let mut r = Roads::default();
    let h0 = r.add_node([-10.0, 0.0]);
    let h1 = r.add_node([10.0, 0.0]);
    let v0 = r.add_node([0.0, -10.0]);
    let v1 = r.add_node([0.0, 10.0]);
    r.add_segment(h0, h1, 0).unwrap();
    r.add_segment(v0, v1, 0).unwrap();
    let a = r.add_node([-5.0, -5.0]);
    let b = r.add_node([5.0, 5.0]);
    let (samples, distances, _, _) = bake_segment(r.node_pos(a), r.node_pos(b), &None);
    let crossings = r.find_crossings(&samples, &distances);
    assert_eq!(
        crossings.len(),
        2,
        "both roads at the shared crossing must be represented"
    );
}

#[test]
fn intersection_preview_does_not_mutate_graph() {
    let mut r = Roads::default();
    let a = r.add_node([-10.0, 0.0]);
    let b = r.add_node([10.0, 0.0]);
    r.add_segment(a, b, 0).unwrap();
    let start = r.add_node([0.0, -10.0]);
    let before_nodes = r.nodes.len();
    let before_segments = r.segments.len();
    let points = r.preview_segment_intersections(start, [0.0, 10.0], None);
    assert_eq!(points.len(), 1);
    assert_eq!(r.nodes.len(), before_nodes);
    assert_eq!(r.segments.len(), before_segments);
}

#[test]
fn auto_intersection_failure_is_atomic() {
    let mut r = Roads::default();
    let a = r.add_node([-10.0, 0.0]);
    let b = r.add_node([10.0, 0.0]);
    r.add_segment(a, b, 0).unwrap();
    let c = r.add_node([0.0, -10.0]);
    let d = r.add_node([0.0, 10.0]);
    let before_nodes = r.nodes.len();
    let before_segments = r.segments.len();
    assert!(r
        .add_segment_auto(c, d, 99, None, ElevationMode::Follow)
        .is_err());
    assert_eq!(r.nodes.len(), before_nodes);
    assert_eq!(r.segments.len(), before_segments);
}

#[test]
fn straight_crosses_quadratic_twice() {
    let mut r = Roads::default();
    let n0 = r.add_node([-20.0, 0.0]);
    let n1 = r.add_node([20.0, 0.0]);
    r.add_quadratic_segment(n0, n1, 0, [0.0, -10.0]).unwrap();
    let a = r.add_node([-30.0, -4.0]);
    let b = r.add_node([30.0, -4.0]);
    let seg_ids = r
        .add_segment_auto(a, b, 0, None, ElevationMode::Follow)
        .unwrap();
    assert_eq!(seg_ids.len(), 3);
}

#[test]
fn auto_intersection_splits_straight() {
    let mut r = Roads::default();
    let a = r.add_node([-20.0, 0.0]);
    let b = r.add_node([20.0, 0.0]);
    r.add_segment(a, b, 0).unwrap();
    let c = r.add_node([0.0, -20.0]);
    let d = r.add_node([0.0, 20.0]);
    let seg_ids = r
        .add_segment_auto(c, d, 0, None, ElevationMode::Follow)
        .unwrap();
    assert_eq!(seg_ids.len(), 2);
}

#[test]
fn quadratic_roundtrips_through_split() {
    let mut r = Roads::default();
    let a = r.add_node([0.0, 0.0]);
    let b = r.add_node([20.0, 0.0]);
    let s = r.add_quadratic_segment(a, b, 0, [10.0, 10.0]).unwrap();
    let original_len = r.get_segment(s).unwrap().length;
    let original_mid = r.centerline_at(s, original_len * 0.5).0;
    let (new_node, _) = r.split_segment(s, original_len * 0.5).unwrap();
    let n = r.get_node(new_node).unwrap().pos;
    assert!((n[0] - original_mid[0]).abs() < 1.0);
    assert!((n[1] - original_mid[1]).abs() < 1.0);
}

#[test]
fn snap_curve_endpoint_perpendicular() {
    let mut r = Roads::default();
    let a = r.add_node([0.0, 0.0]);
    let b = r.add_node([10.0, 0.0]);
    r.add_segment(a, b, 0).unwrap();
    let snapped = r.snap_curve_endpoint(a, [5.0, 5.0]);
    assert!((snapped[0]).abs() < 1e-3);
    let expected_dist = (5.0f32 * 5.0 + 5.0 * 5.0).sqrt();
    assert!((snapped[1].abs() - expected_dist).abs() < 0.1);
}

#[test]
fn node_road_tangents_point_outward_from_curved_endpoints() {
    let mut roads = Roads::default();
    let start = roads.add_node([0.0, 0.0]);
    let end = roads.add_node([20.0, 0.0]);
    roads
        .add_quadratic_segment(start, end, 0, [0.0, 10.0])
        .unwrap();

    let start_tangent = roads.road_tangents_at_node(start);
    assert_eq!(start_tangent.len(), 1);
    assert!(start_tangent[0][0].abs() < 1e-4);
    assert!((start_tangent[0][1] + 1.0).abs() < 1e-4);
    let end_tangent = roads.road_tangents_at_node(end);
    assert_eq!(end_tangent.len(), 1);
    let (_, curve_tangent) = roads.centerline_at(0, roads.get_segment(0).unwrap().length);
    assert!((end_tangent[0][0] - curve_tangent[0]).abs() < 1e-4);
    assert!((end_tangent[0][1] - curve_tangent[1]).abs() < 1e-4);
}

#[test]
fn quadratic_tangent_fit_aligns_both_road_endpoints() {
    let mut roads = Roads::default();
    let start = roads.add_node([0.0, 0.0]);
    let start_parent = roads.add_node([-30.0f32 * 0.8660254, -15.0]);
    let end = roads.add_node([10.0, 0.0]);
    let end_parent = roads.add_node([10.0 + 30.0 * 0.8660254, -15.0]);
    roads.add_segment(start, start_parent, 0).unwrap();
    roads.add_segment(end, end_parent, 0).unwrap();

    let control = roads
        .quadratic_control_aligned_to_node_tangents(start, end, [5.0, 3.0])
        .unwrap();
    assert!((control[0] - 5.0).abs() < 1e-3);
    assert!((control[1] - 5.0 / 3.0f32.sqrt()).abs() < 1e-3);
}

#[test]
fn trajectory_ray_skips_roads_attached_to_its_start_node() {
    let mut roads = Roads::default();
    let start = roads.add_node([0.0, 0.0]);
    let parent_end = roads.add_node([10.0, 0.0]);
    let cross_a = roads.add_node([5.0, -5.0]);
    let cross_b = roads.add_node([5.0, 5.0]);
    roads.add_segment(start, parent_end, 0).unwrap();
    let target = roads.add_segment(cross_a, cross_b, 0).unwrap();

    let hit = roads
        .ray_hit_road_from_node(start, [1.0, 0.0], 10.0)
        .unwrap();
    assert_eq!(hit.0, target);
    assert!((hit.2[0] - 5.0).abs() < 1e-4);
    assert!(hit.2[1].abs() < 1e-4);
}

#[test]
fn shared_polyline_projection_returns_point_and_distance() {
    let samples = vec![[0.0, 0.0], [5.0, 0.0], [10.0, 0.0]];
    let distances = vec![0.0, 5.0, 10.0];
    let (distance, point, distance_sq) =
        closest_point_on_polyline(&samples, &distances, [7.0, 3.0]).unwrap();
    assert!((distance - 7.0).abs() < 1e-6);
    assert!((point[0] - 7.0).abs() < 1e-6 && point[1].abs() < 1e-6);
    assert!((distance_sq - 9.0).abs() < 1e-6);
}

#[test]
fn junction_outline_handles_three_skewed_unequal_approaches() {
    let mut roads = Roads::default();
    let junction = roads.add_node([0.0, 0.0]);
    let west = roads.add_node([-20.0, 0.0]);
    let north_east = roads.add_node([12.0, 18.0]);
    let south_east = roads.add_node([16.0, -12.0]);
    roads.add_segment(west, junction, 0).unwrap();
    roads.add_segment(junction, north_east, 1).unwrap();
    roads.add_segment(junction, south_east, 2).unwrap();
    let (outline, dominant_profile) = roads.junction_outline(junction).unwrap();
    assert!(
        outline.len() >= 3,
        "junction outline must be a valid polygon"
    );
    assert_eq!(dominant_profile, 2);
    assert!(outline.iter().all(|p| p[0].is_finite() && p[1].is_finite()));
}

#[test]
fn cross_section_budget_enforces_minimum_lane_width_and_supports_asymmetry() {
    let mut profile = RoadProfile::default_profiles().remove(0);
    assert!((profile.width - 9.5).abs() < 1e-6);
    assert!((profile.carriageway_width() - 6.0).abs() < 1e-6);
    assert!((profile.lane_width() - 3.0).abs() < 1e-6);
    profile.left_sidewalk_width = Some(0.0);
    profile.right_sidewalk_width = Some(2.0);
    assert!((profile.carriageway_width() - 7.0).abs() < 1e-6);
    assert!(profile.validate().is_ok());
    profile.width = 6.0;
    assert!(profile
        .validate()
        .unwrap_err()
        .contains("minimum lane width"));
}

#[test]
fn asymmetric_lane_sides_support_one_way_and_creation_direction() {
    let mut profile = RoadProfile::default_profiles().remove(0);
    profile.width = 12.5;
    profile.left_sidewalk_width = Some(1.5);
    profile.right_sidewalk_width = Some(1.5);
    profile.left_shoulder_width = Some(0.25);
    profile.right_shoulder_width = Some(0.25);
    profile.left_lanes = Some(0);
    profile.right_lanes = Some(3);
    profile.lanes = 3;
    profile.direction = RoadDirection::TwoWay;
    assert_eq!(profile.effective_direction(), RoadDirection::OneWayAToB);
    assert_eq!(profile.lane_count_on(0), 3);
    assert_eq!(profile.lane_count_on(1), 0);
    assert!((profile.lane_width() - 3.0).abs() < 1e-6);
    assert!(profile.validate().is_ok());

    let mut roads = Roads::default();
    let a = roads.add_node([0.0, 0.0]);
    let b = roads.add_node([20.0, 0.0]);
    let profile_id = roads.add_profile(profile).unwrap();
    let segment = roads.add_segment(a, b, profile_id).unwrap();
    let first_right_lane = roads.lane_point_on_side(segment, 0, 0, 10.0);
    assert!((first_right_lane[1] - 1.5).abs() < 1e-5);
    assert_eq!(roads.default_lane(segment, true), 0);
    assert_eq!(roads.sidewalk_side_for_segment(segment, true), 0);

    let mut one_sided_walk = roads.get_profile(profile_id).unwrap().clone();
    one_sided_walk.left_sidewalk_width = Some(0.0);
    one_sided_walk.right_sidewalk_width = Some(3.0);
    roads.update_profile(profile_id, one_sided_walk).unwrap();
    assert_eq!(roads.sidewalk_side_for_segment(segment, false), 0);

    let mut flipped = roads.get_profile(profile_id).unwrap().clone();
    flipped.left_lanes = Some(3);
    flipped.right_lanes = Some(0);
    flipped.direction = RoadDirection::OneWayBToA;
    roads.update_profile(profile_id, flipped).unwrap();
    let first_left_lane = roads.lane_point_on_side(segment, 1, 0, 10.0);
    assert!((first_left_lane[1] + 1.5).abs() < 1e-5);
    assert_eq!(
        roads.get_profile(profile_id).unwrap().effective_direction(),
        RoadDirection::OneWayBToA
    );
}

#[test]
fn ordered_cross_section_offsets_match_asymmetric_sides() {
    let mut profile = RoadProfile::default_profiles().remove(0);
    profile.width = 13.0;
    profile.left_sidewalk_width = Some(2.0);
    profile.right_sidewalk_width = Some(1.0);
    profile.left_shoulder_width = Some(0.5);
    profile.right_shoulder_width = Some(0.25);
    profile.left_lanes = Some(2);
    profile.right_lanes = Some(2);
    profile.lanes = 4;
    let left = profile.cross_section_on(1);
    let right = profile.cross_section_on(0);
    assert!(left.shoulder_outer < left.shoulder_inner);
    assert!(left.curb_outer < left.curb_inner);
    assert!(left.sidewalk_outer < left.sidewalk_inner);
    assert!(right.shoulder_outer > right.shoulder_inner);
    assert!(right.curb_outer > right.curb_inner);
    assert!(right.sidewalk_outer > right.sidewalk_inner);
    assert!((left.shoulder_outer - left.sidewalk_outer - 2.0).abs() < 1e-5);
    assert!((right.sidewalk_outer - right.shoulder_outer - 1.0).abs() < 1e-5);
}

#[test]
fn ordered_cross_section_handles_one_way_without_sidewalks() {
    let mut profile = RoadProfile::default_profiles().remove(0);
    profile.left_lanes = Some(0);
    profile.right_lanes = Some(2);
    profile.lanes = 2;
    profile.direction = RoadDirection::OneWayAToB;
    profile.left_sidewalk_width = Some(0.0);
    profile.right_sidewalk_width = Some(0.0);
    let left = profile.cross_section_on(1);
    let right = profile.cross_section_on(0);
    assert_eq!(left.sidewalk_inner, left.sidewalk_outer);
    assert_eq!(right.sidewalk_inner, right.sidewalk_outer);
    assert_eq!(left.carriageway_edge, 0.0);
    assert!(right.carriageway_edge > 0.0);
}

#[test]
fn legacy_lane_counts_split_evenly_by_side() {
    let mut profile = RoadProfile::default_profiles().remove(0);
    profile.lanes = 4;
    profile.left_lanes = None;
    profile.right_lanes = None;
    assert_eq!(profile.lane_count_on(0), 2);
    assert_eq!(profile.lane_count_on(1), 2);
    profile.lanes = 3;
    assert_eq!(profile.lane_count_on(0), 2);
    assert_eq!(profile.lane_count_on(1), 1);
}

#[test]
fn junction_triangles_preserve_approach_materials_and_grade_deterministically() {
    let mut roads = Roads::default();
    let center = roads.add_node([0.0, 0.0]);
    let approaches = [
        ([20.0, 0.0], "asphalt", 0.0),
        ([0.0, 20.0], "concrete", 0.4),
        ([-20.0, 0.0], "gravel", -0.2),
        ([0.0, -20.0], "dirt", 0.15),
    ];
    for (index, (position, surface, grade)) in approaches.iter().enumerate() {
        let profile_id = if index == 0 {
            0
        } else {
            let mut profile = roads.profiles[0].clone();
            profile.name = format!("Test {}", surface);
            profile.surface = (*surface).into();
            roads.add_profile(profile).unwrap()
        };
        let end = roads.add_node(*position);
        let segment = roads.add_segment(center, end, profile_id).unwrap();
        roads.get_segment_mut(segment).unwrap().elevation =
                // All four segments share this node at their A endpoint, so its height must agree.
                // Put the varying grade at each far endpoint instead.
                ElevationMode::Fixed { a: 0.0, b: *grade + 0.1 };
    }
    let terrain = Terrain::default_world();
    let first = roads.junction_triangles(center, &terrain).unwrap();
    let second = roads.junction_triangles(center, &terrain).unwrap();
    assert_eq!(first, second, "junction output must be deterministic");
    let surfaces: std::collections::HashSet<_> = first
        .iter()
        .map(|triangle| triangle.surface.as_str())
        .collect();
    assert_eq!(
        surfaces.len(),
        4,
        "all four approach materials must survive"
    );
    assert!(first.iter().all(|triangle| triangle
        .positions
        .iter()
        .flatten()
        .all(|v| v.is_finite())));
    assert!(
        first.iter().any(|triangle| {
            let ys = triangle.positions.map(|point| point[1]);
            (ys[0] - ys[1]).abs() > 1e-4 || (ys[0] - ys[2]).abs() > 1e-4
        }),
        "graded approaches should produce a non-flat junction mesh"
    );
}

#[test]
fn junction_triangles_handle_varied_arm_counts_and_skewed_approaches() {
    for count in [3usize, 4, 5, 6, 8] {
        let mut roads = Roads::default();
        let center = roads.add_node([3.0, -2.0]);
        for arm in 0..count {
            let angle = std::f32::consts::TAU * arm as f32 / count as f32
                + if arm % 2 == 0 { 0.07 } else { -0.04 };
            let length = 18.0 + (arm % 3) as f32 * 4.0;
            let end = roads.add_node([3.0 + angle.cos() * length, -2.0 + angle.sin() * length]);
            let profile_id = if arm % 2 == 0 {
                0
            } else {
                let mut profile = roads.profiles[0].clone();
                profile.name = format!("Asymmetric {}", arm);
                profile.width = 11.0;
                profile.left_lanes = Some(0);
                profile.right_lanes = Some(2);
                profile.lanes = 2;
                profile.direction = RoadDirection::OneWayAToB;
                roads.add_profile(profile).unwrap()
            };
            roads.add_segment(center, end, profile_id).unwrap();
        }
        let mesh = roads
            .junction_triangles(center, &Terrain::default_world())
            .unwrap();
        assert!(
            !mesh.is_empty(),
            "{}-arm junction should produce triangles",
            count
        );
        for triangle in mesh {
            let [a, b, c] = triangle.positions;
            let ab = [b[0] - a[0], b[2] - a[2]];
            let ac = [c[0] - a[0], c[2] - a[2]];
            let area_twice = (ab[0] * ac[1] - ab[1] * ac[0]).abs();
            assert!(
                area_twice > 1e-5,
                "{}-arm junction contains a degenerate triangle",
                count
            );
            assert!(triangle
                .positions
                .iter()
                .flatten()
                .all(|value| value.is_finite()));
        }
    }
}

#[test]
fn junction_mouths_match_road_heights_and_lane_connectors_exist() {
    let mut roads = Roads::default();
    let center = roads.add_node([0.0, 0.0]);
    let mut segments = Vec::new();
    for (pos, end) in [
        ([30.0, 0.0], 1.5),
        ([0.0, 30.0], -1.0),
        ([-30.0, 0.0], 0.5),
        ([0.0, -30.0], 0.0),
    ] {
        let node = roads.add_node(pos);
        let seg = roads.add_segment(center, node, 0).unwrap();
        roads.get_segment_mut(seg).unwrap().elevation = ElevationMode::Fixed { a: 0.0, b: end };
        segments.push(seg);
    }
    let terrain = Terrain::default_world();
    let mesh = roads.junction_triangles(center, &terrain).unwrap();
    assert!(mesh
        .iter()
        .all(|t| t.positions.iter().flatten().all(|v| v.is_finite())));
    // The junction perimeter must meet each trimmed carriageway edge at
    // the same horizontal position and interpolated road elevation.
    for &seg in &segments {
        let trim = roads.junction_trim_distance(center, seg).unwrap();
        let height = roads.height_at_distance(seg, trim, &terrain);
        let (mid, tangent) = roads.centerline_at(seg, trim);
        let half = roads.profiles[0].carriageway_width_on(0);
        let edge = [mid[0] - tangent[1] * half, mid[1] + tangent[0] * half];
        assert!(
            mesh.iter()
                .flat_map(|t| t.positions)
                .any(|p| (p[0] - edge[0]).abs() < 1e-3
                    && (p[2] - edge[1]).abs() < 1e-3
                    && (p[1] - height).abs() < 1e-3),
            "junction boundary must match road {seg} at its mouth"
        );
    }
    let lanes = roads.lane_connections(center, &terrain);
    for &from in &segments {
        for &to in segments.iter().filter(|&&s| s != from) {
            assert!(lanes
                .iter()
                .any(|c| c.from_segment == from && c.to_segment == to));
        }
    }
}

#[test]
fn distance_along_projects_and_clamps() {
    let mut r = Roads::default();
    let a = r.add_node([0.0, 0.0]);
    let b = r.add_node([10.0, 0.0]);
    let s = r.add_segment(a, b, 0).unwrap();
    assert!((r.distance_along(s, [3.0, 0.0]) - 3.0).abs() < 1e-6);
    assert!((r.distance_along(s, [3.0, 2.0]) - 3.0).abs() < 1e-6);
    assert!((r.distance_along(s, [-5.0, 0.0]) - 0.0).abs() < 1e-6);
    assert!((r.distance_along(s, [20.0, 0.0]) - 10.0).abs() < 1e-6);
}

#[test]
fn two_arm_bend_gets_patch_but_straight_join_does_not() {
    let mut roads = Roads::default();
    let a = roads.add_node([-20.0, 0.0]);
    let bend = roads.add_node([0.0, 0.0]);
    let b = roads.add_node([0.0, 20.0]);
    roads.add_segment(a, bend, 0).unwrap();
    roads.add_segment(bend, b, 0).unwrap();
    roads.rebuild_adjacency();
    assert!(roads
        .junction_triangles(bend, &Terrain::flat(4, 4, 1.0, 0))
        .is_some());
    let mut straight = Roads::default();
    let a = straight.add_node([-20.0, 0.0]);
    let mid = straight.add_node([0.0, 0.0]);
    let b = straight.add_node([20.0, 0.0]);
    straight.add_segment(a, mid, 0).unwrap();
    straight.add_segment(mid, b, 0).unwrap();
    assert!(straight.junction_outline(mid).is_none());
}

#[test]
fn junction_rejects_inconsistent_shared_endpoint_heights() {
    let mut roads = Roads::default();
    let center = roads.add_node([0.0, 0.0]);
    let a = roads.add_node([-20.0, 0.0]);
    let b = roads.add_node([20.0, 0.0]);
    let c = roads.add_node([0.0, 20.0]);
    let s0 = roads.add_segment(a, center, 0).unwrap();
    let s1 = roads.add_segment(center, b, 0).unwrap();
    let s2 = roads.add_segment(center, c, 0).unwrap();
    if let Some(segment) = roads.get_segment_mut(s0) {
        segment.elevation = ElevationMode::Fixed { a: 0.0, b: 0.0 };
    }
    if let Some(segment) = roads.get_segment_mut(s1) {
        segment.elevation = ElevationMode::Fixed { a: 2.0, b: 2.0 };
    }
    if let Some(segment) = roads.get_segment_mut(s2) {
        segment.elevation = ElevationMode::Fixed { a: 0.0, b: 0.0 };
    }
    roads.rebuild_adjacency();
    assert!(roads
        .junction_triangles(center, &Terrain::flat(4, 4, 1.0, 0))
        .is_none());
}

#[test]
fn junction_trim_distance_finds_boundary_and_ignores_non_junctions() {
    let mut roads = Roads::default();
    let center = roads.add_node([0.0, 0.0]);
    let west = roads.add_node([-30.0, 0.0]);
    let east = roads.add_node([30.0, 0.0]);
    let north = roads.add_node([0.0, 30.0]);
    let west_seg = roads.add_segment(west, center, 0).unwrap();
    roads.add_segment(center, east, 0).unwrap();
    roads.add_segment(center, north, 0).unwrap();
    roads.rebuild_adjacency();
    let trim = roads.junction_trim_distance(center, west_seg).unwrap();
    assert!(
        trim > 0.0 && trim < 12.0,
        "expected trim at carriageway footprint, got {trim}"
    );

    let mut bend = Roads::default();
    let a = bend.add_node([-20.0, 0.0]);
    let corner = bend.add_node([0.0, 0.0]);
    let b = bend.add_node([0.0, 20.0]);
    let segment = bend.add_segment(a, corner, 0).unwrap();
    bend.add_segment(corner, b, 0).unwrap();
    bend.rebuild_adjacency();
    assert!(bend.junction_trim_distance(corner, segment).is_some());
}

#[test]
fn aabb_query_finds_a_long_straight_road_with_no_sample_inside() {
    let mut roads = Roads::default();
    let a = roads.add_node([-492.0, -409.6]);
    let b = roads.add_node([492.0, -409.6]);
    let segment = roads.add_segment(a, b, 0).unwrap();
    assert_eq!(
        roads.segment_ids_in_aabb([0.0, -512.0], [256.0, -256.0]),
        vec![segment]
    );
    assert!(roads
        .segment_ids_in_aabb([0.0, -256.0], [256.0, 0.0])
        .is_empty());
}

#[test]
fn raised_roads_pass_over_and_keep_their_slope_when_cut() {
    let mut roads = Roads::default();
    let terrain = Terrain::flat(64, 64, 10.0, 1000);
    let ground = terrain.height_at_world(0.0, 0.0);
    let [w, e, s, n] =
        [[-100.0, 0.0], [100.0, 0.0], [0.0, -100.0], [0.0, 100.0]].map(|p| roads.add_node(p));
    roads.add_segment(w, e, 0).unwrap();
    let high = ElevationMode::Fixed {
        a: ground + 8.0,
        b: ground + 8.0,
    };
    let over = roads
        .add_segment_auto_over(s, n, 0, None, high, Some(&terrain))
        .unwrap();
    assert_eq!(over.len(), 1, "a road 8 m up makes no junction");

    let slope = ElevationMode::Fixed { a: 0.0, b: 10.0 };
    roads.segments.last_mut().unwrap().elevation = slope;
    let (_, second) = roads.split_segment(over[0], 50.0).unwrap();
    let heights = [over[0], second].map(|id| roads.get_segment(id).unwrap().elevation);
    assert!(matches!(heights[0], ElevationMode::Fixed { a, b } if a == 0.0 && (b - 2.5).abs() < 0.01));
    assert!(matches!(heights[1], ElevationMode::Fixed { a, b } if b == 10.0 && (a - 2.5).abs() < 0.01));
}

#[test]
fn ground_road_preview_ignores_a_raised_deck() {
    let terrain = Terrain::flat(64, 64, 1.0, 0);
    let mut r = Roads::default();
    let (a, b) = (r.add_node([10.0, 30.0]), r.add_node([50.0, 30.0]));
    r.add_segment_auto(a, b, 0, None, ElevationMode::Fixed { a: 6.0, b: 6.0 })
        .unwrap();
    let c = r.add_node([30.0, 10.0]);
    let under =
        r.preview_crossings_over(c, [30.0, 50.0], None, ElevationMode::Follow, &terrain);
    assert!(under.is_empty(), "{under:?}");
    assert_eq!(r.preview_segment_intersections(c, [30.0, 50.0], None).len(), 1);
}

/// A ground road along x on ground at 50 m, and a new sloping one drawn
/// across it at `from` and `to`.
fn undercuts_a_ground_road(
    from: [f32; 2],
    to: [f32; 2],
    curve: Option<CurveType>,
    heights: [f32; 2],
) -> bool {
    let mut terrain = Terrain::flat(160, 160, 4.0, (50.0 / crate::HEIGHT_UNIT) as u16);
    terrain.origin = [-320.0, -320.0];
    let mut roads = Roads::default();
    roads.profiles = RoadProfile::default_profiles();
    let (a, b) = (roads.add_node([-150.0, 0.0]), roads.add_node([150.0, 0.0]));
    roads.add_segment(a, b, 0).unwrap();
    let ground = terrain.height_at_world(0.0, 0.0);
    let heights = heights.map(|lift| ground + lift);
    roads.undercuts(from, to, &roads.profiles[0], curve.as_ref(), Some(heights), &terrain)
}

#[test]
fn a_level_meeting_does_not_excuse_an_undercut_elsewhere() {
    // Crosses level near one end, then 12 m down where the curve comes back.
    let hook = Some(CurveType::CubicBezier {
        ctrl_a: [-80.0, 90.0],
        ctrl_b: [80.0, 90.0],
    });
    assert!(undercuts_a_ground_road([-80.0, -5.0], [80.0, -5.0], hook, [0.0, -14.0]));
}

#[test]
fn level_meetings_are_not_undercuts() {
    for lift in [0.0, -2.0, -4.0] {
        for to in [[0.0, 100.0], [70.0, 70.0]] {
            let from = [-to[0], -to[1]];
            assert!(!undercuts_a_ground_road(from, to, None, [lift; 2]), "{lift} m towards {to:?}");
        }
        let (from, to) = ([0.0, 100.0], [0.0, 0.0]);
        assert!(!undercuts_a_ground_road(from, to, None, [lift - 10.0, lift]), "ending {lift} m");
    }
}

#[test]
fn a_deep_cut_banks_back_without_a_wall() {
    let mut terrain = Terrain::flat(160, 160, 4.0, (50.0 / crate::HEIGHT_UNIT) as u16);
    terrain.origin = [-320.0, -320.0];
    let mut roads = Roads::default();
    roads.profiles = RoadProfile::default_profiles();
    let a = roads.add_node([-100.0, 0.0]);
    let b = roads.add_node([100.0, 0.0]);
    let floor = ElevationMode::Fixed { a: 5.0, b: 5.0 };
    roads
        .add_segment_auto_over(a, b, 0, None, floor, Some(&terrain))
        .unwrap();
    RoadGrader::default().sync(&roads, &mut terrain);
    let mut previous = terrain.height_at(0.0, 0.0);
    for i in 1..=30 {
        let height = terrain.height_at(0.0, i as f32 * 4.0);
        assert!(height - previous < 3.5, "wall at {} m: {previous} to {height}", i * 4);
        previous = height;
    }
}

// World convention: +x east, +z south, seen from above. A driver heading
// (x, z) has (-z, x) on the right, so eastbound traffic keeps to +z.
fn is_on_right(heading: [f32; 2], from_center: [f32; 2]) -> bool {
    from_center[0] * -heading[1] + from_center[1] * heading[0] > 0.1
}

/// A crossing at the origin; `inward[i]` stores arm `i` from its far end.
fn crossing_with(
    profiles: &[RoadProfile; 4],
    inward: [bool; 4],
) -> (Roads, u32, Vec<(u32, [f32; 2])>) {
    let mut roads = Roads::default();
    let center = roads.add_node([0.0, 0.0]);
    let mut arms = Vec::new();
    for (i, dir) in [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0], [0.0, -1.0]]
        .into_iter()
        .enumerate()
    {
        let mut profile = profiles[i].clone();
        profile.name = format!("arm {i}");
        let profile = roads.add_profile(profile).unwrap();
        let far = roads.add_node([dir[0] * 60.0, dir[1] * 60.0]);
        let (a, b) = if inward[i] { (far, center) } else { (center, far) };
        arms.push((roads.add_segment(a, b, profile).unwrap(), dir));
    }
    roads.rebuild_adjacency();
    (roads, center, arms)
}

fn with_lanes(back: u8, ahead: u8) -> RoadProfile {
    let mut profile = RoadProfile::default_profiles().remove(1);
    profile.left_lanes = Some(back);
    profile.right_lanes = Some(ahead);
    profile.lanes = back + ahead;
    profile
}

#[test]
fn lanes_and_sidewalks_keep_to_the_drivers_right() {
    let mut roads = Roads::default();
    let a = roads.add_node([0.0, 0.0]);
    let b = roads.add_node([40.0, 0.0]);
    let profile = roads.add_profile(with_lanes(1, 2)).unwrap();
    let seg = roads.add_segment(a, b, profile).unwrap();
    for (a_to_b, z) in [(true, 1.0), (false, -1.0)] {
        let lane = roads.lane_point(seg, roads.default_lane(seg, a_to_b), 20.0);
        assert!(lane[1] * z > 0.1, "a_to_b {a_to_b}: lane at {lane:?}");
        let side = roads.sidewalk_side_for_segment(seg, a_to_b);
        assert!(roads.sidewalk_point(seg, side, 20.0)[1] * z > 0.1);
    }
    // Two lanes ahead, one back: the wider half is on the A-to-B right.
    let ahead = (0..3)
        .filter(|&lane| roads.lane_point(seg, lane, 20.0)[1] > 0.0)
        .count();
    assert_eq!(ahead, 2);
}

#[test]
fn junction_lane_connections_follow_right_hand_traffic() {
    use crate::junction::Turn;
    let terrain = Terrain::flat(64, 64, 4.0, 0);
    let two_way = with_lanes(2, 2);
    let uneven = with_lanes(1, 3);
    let (ahead, back) = (with_lanes(0, 2), with_lanes(2, 0));
    let cases = [
        [&two_way, &two_way, &two_way, &two_way],
        [&uneven, &two_way, &uneven, &uneven],
        [&ahead, &back, &two_way, &uneven],
        [&back, &ahead, &ahead, &back],
    ];
    for (case, profiles) in cases.into_iter().enumerate() {
        for inward in [[true; 4], [false; 4], [true, false, false, true]] {
            let (roads, center, arms) = crossing_with(&profiles.map(Clone::clone), inward);
            let connections = roads.lane_connections(center, &terrain);
            let far = |seg: u32| {
                let s = roads.get_segment(seg).unwrap();
                if s.a == center {
                    s.b
                } else {
                    s.a
                }
            };
            for &(from, from_dir) in &arms {
                for &(to, to_dir) in arms.iter().filter(|arm| arm.0 != from) {
                    let open = roads.can_traverse(from, far(from), center)
                        && roads.can_traverse(to, center, far(to));
                    let found: Vec<_> = connections
                        .iter()
                        .filter(|c| c.from_segment == from && c.to_segment == to)
                        .collect();
                    assert_eq!(!found.is_empty(), open, "case {case} {inward:?}");
                    let heading = [-from_dir[0], -from_dir[1]];
                    let turn = if to_dir == heading {
                        Turn::Through
                    } else if is_on_right(heading, to_dir) {
                        Turn::Right
                    } else {
                        Turn::Left
                    };
                    for c in found {
                        assert_eq!(c.turn, turn, "case {case} {inward:?}");
                        let (start, end) = (c.points[0], c.points[c.points.len() - 1]);
                        assert!(is_on_right(heading, [start[0], start[2]]));
                        assert!(is_on_right(to_dir, [end[0], end[2]]));
                    }
                }
            }
        }
    }
}

#[test]
fn dead_end_turns_start_on_the_drivers_right() {
    let terrain = Terrain::flat(64, 64, 4.0, 0);
    let mut roads = Roads::default();
    let a = roads.add_node([-30.0, 0.0]);
    let b = roads.add_node([30.0, 0.0]);
    let profile = roads.add_profile(with_lanes(1, 2)).unwrap();
    roads.add_segment(a, b, profile).unwrap();
    roads.rebuild_adjacency();
    for (node, heading, lanes) in [(b, [1.0, 0.0], 2), (a, [-1.0, 0.0], 1)] {
        let turns = roads.dead_end_lane_connections(node, &terrain);
        assert_eq!(turns.len(), lanes);
        for turn in turns {
            assert!(is_on_right(heading, [0.0, turn.points[0][2]]));
            assert!(!is_on_right(heading, [0.0, turn.points.last().unwrap()[2]]));
        }
    }
}

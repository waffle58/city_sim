use super::*;

#[test]
fn orphan_cleanup_only_removes_nodes_created_by_the_cancelled_action() {
    let mut roads = Roads::default();
    let unrelated_orphan = roads.add_node([0.0, 0.0]);
    let pending_orphan = roads.add_node([10.0, 0.0]);
    let connected_a = roads.add_node([20.0, 0.0]);
    let connected_b = roads.add_node([30.0, 0.0]);
    roads.add_segment(connected_a, connected_b, 0).unwrap();

    assert_eq!(roads.remove_orphan_nodes(&[pending_orphan]), 1);
    assert!(roads.get_node(unrelated_orphan).is_some());
    assert!(roads.get_node(pending_orphan).is_none());
    assert!(roads.get_node(connected_a).is_some());
    assert!(roads.get_node(connected_b).is_some());
}

#[test]
fn cancelling_a_placement_rejoins_the_roads_it_split() {
    let mut roads = Roads::default();
    let a = roads.add_node([0.0, 0.0]);
    let b = roads.add_node([60.0, 0.0]);
    let segment = roads
        .add_quadratic_segment_with_elevation(a, b, 0, [30.0, 20.0], ElevationMode::Follow)
        .unwrap();
    roads.rebuild_adjacency();
    let length = roads.get_segment(segment).unwrap().length;

    let (first, _) = roads.split_segment(segment, length * 0.6).unwrap();
    let (second, _) = roads.split_segment(segment, length * 0.2).unwrap();
    let loose = roads.add_node([5.0, 40.0]);

    assert_eq!(roads.cancel_nodes(&[first, second, loose]), 3);
    assert_eq!(roads.nodes.len(), 2);
    assert_eq!(roads.segments.len(), 1);
    let restored = roads.get_segment(segment).unwrap();
    assert_eq!((restored.a, restored.b), (a, b));
    assert!((restored.length - length).abs() < 1e-3);
}

#[test]
fn following_roads_track_and_smooth_terrain_between_their_nodes() {
    let mut terrain = Terrain::flat(32, 32, 1.0, 0);
    terrain.set_raw(16, 16, 100);
    let mut roads = Roads::default();
    let start = [terrain.origin[0] + 4.0, terrain.origin[1] + 16.0];
    let end = [terrain.origin[0] + 28.0, terrain.origin[1] + 16.0];
    let a = roads.add_node(start);
    let b = roads.add_node(end);
    let segment_id = roads.add_segment(a, b, 0).unwrap();
    let segment = roads.get_segment(segment_id).unwrap();

    let start_height = roads.height_at_distance(segment_id, 0.0, &terrain);
    let midpoint_height = roads.height_at_distance(segment_id, segment.length * 0.5, &terrain);
    let end_height = roads.height_at_distance(segment_id, segment.length, &terrain);

    assert_eq!(start_height, 0.0);
    assert!(midpoint_height > 0.0);
    assert!(midpoint_height < 5.0);
    assert_eq!(end_height, 0.0);
}

#[test]
fn terrain_follow_profiles_apply_offsets_but_fixed_roads_remain_absolute() {
    let terrain = Terrain::flat(32, 32, 1.0, 0);
    let mut roads = Roads::default();
    let a = roads.add_node([-8.0, 0.0]);
    let b = roads.add_node([8.0, 0.0]);
    let segment_id = roads.add_segment(a, b, 0).unwrap();
    let mut profile = roads.get_profile(0).unwrap().clone();
    profile.terrain_offset = -2.5;
    roads.update_profile(0, profile).unwrap();

    assert!((roads.height_at_distance(segment_id, 8.0, &terrain) + 2.5).abs() < 1e-4);

    roads.get_segment_mut(segment_id).unwrap().elevation =
        ElevationMode::Fixed { a: 3.0, b: 3.0 };
    assert!((roads.height_at_distance(segment_id, 8.0, &terrain) - 3.0).abs() < 1e-4);
}

use super::*;
#[test]
fn spatial_node_index_rebuilds_after_node_movement() {
    let mut roads = Roads::default();
    let near = roads.add_node([2.0, 3.0]);
    roads.add_node([900.0, 900.0]);
    assert_eq!(roads.pick_node([2.5, 3.0], 4.0), Some(near));
    assert_eq!(roads.move_nodes(&[(near, [120.0, 120.0])]), 1);
    assert_eq!(roads.pick_node([120.0, 120.0], 1.0), Some(near));
    assert_eq!(roads.pick_node([2.5, 3.0], 1.0), None);
}
#[test]
fn spatial_segment_index_preserves_exact_nearest_result() {
    let mut roads = Roads::default();
    let a = roads.add_node([0.0, 0.0]);
    let b = roads.add_node([100.0, 0.0]);
    roads.add_segment(a, b, 0).unwrap();
    let c = roads.add_node([1000.0, 1000.0]);
    let d = roads.add_node([1100.0, 1000.0]);
    roads.add_segment(c, d, 0).unwrap();
    let hit = roads.closest_segment([25.0, 2.0], 4.0).unwrap();
    assert_eq!(hit.0, 0);
    assert!((hit.1 - 25.0).abs() < 0.5);
    assert!((hit.2[0] - 25.0).abs() < 0.5);
    assert!(roads.closest_segment([500.0, 500.0], 4.0).is_none());
}

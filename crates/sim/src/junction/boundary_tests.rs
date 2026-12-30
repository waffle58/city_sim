use super::*;

#[test]
fn convex_hull_preserves_collinear_points_on_multiple_edges_once() {
    let points = vec![
        ([0.0, 0.0, 0.0], 0),
        ([1.0, 0.0, 0.0], 1),
        ([2.0, 0.0, 0.0], 2),
        ([2.0, 0.0, 1.0], 3),
        ([2.0, 0.0, 2.0], 4),
        ([1.0, 0.0, 2.0], 5),
        ([0.0, 0.0, 2.0], 6),
        ([0.0, 0.0, 1.0], 7),
        ([1.0, 0.0, 1.0], 8),
        ([1.0, 0.0, 0.0], 9),
    ];
    let hull = convex_hull(points);
    for owner in [1usize, 3, 5, 7] {
        assert_eq!(
            hull.iter().filter(|(_, id)| *id == owner).count(),
            1,
            "boundary sample {owner} must appear exactly once"
        );
    }
    assert!(
        !hull.iter().any(|(_, owner)| *owner == 8),
        "interior points must not be promoted to the hull"
    );
    assert_eq!(
        hull.iter()
            .filter(|(p, _)| p[0] == 2.0 && p[2] == 2.0)
            .count(),
        1,
        "shared hull corners must not be duplicated"
    );
    let area2: f32 = (0..hull.len())
        .map(|i| {
            let a = xy_test(hull[i].0);
            let b = xy_test(hull[(i + 1) % hull.len()].0);
            a[0] * b[1] - a[1] * b[0]
        })
        .sum();
    assert!(
        area2 > 0.0,
        "hull perimeter must retain counter-clockwise ordering"
    );
}

fn xy_test(p: [f32; 3]) -> [f32; 2] {
    [p[0], p[2]]
}

#[test]
fn convex_hull_rejects_fully_collinear_points() {
    let points = vec![
        ([0.0, 0.0, 0.0], 0),
        ([1.0, 0.0, 0.0], 1),
        ([2.0, 0.0, 0.0], 2),
    ];
    assert!(convex_hull(points).is_empty());
}

fn test_arm(mouth: P, dir: P) -> Arm {
    Arm {
        seg: 0,
        dir,
        plus: 2.0,
        minus: 2.0,
        curb_plus: 2.2,
        curb_minus: 2.2,
        walk_plus: (2.0, 4.0),
        walk_minus: (2.0, 4.0),
        trim: 3.0,
        walk_plus_trim: 3.0,
        walk_minus_trim: 3.0,
        mouth,
        mouth_dir: dir,
        mouth_left: normal(dir),
        mouth_miter_scale: 1.0,
        height: 0.0,
    }
}

#[test]
fn near_straight_bend_threshold_rejects_only_numerical_noise() {
    let mut roads = Roads::default();
    let west = roads.add_node([-30.0, 0.0]);
    let bend = roads.add_node([0.0, 0.0]);
    let angle = 0.5f32.to_radians();
    let east = roads.add_node([30.0 * angle.cos(), 30.0 * angle.sin()]);
    roads.add_segment(west, bend, 0).unwrap();
    roads.add_segment(bend, east, 0).unwrap();
    assert!(
        roads.junction_outline(bend).is_some(),
        "a visible shallow bend needs a shared patch"
    );

    let mut small_bend = Roads::default();
    let west = small_bend.add_node([-30.0, 0.0]);
    let bend = small_bend.add_node([0.0, 0.0]);
    let angle = 0.1f32.to_radians();
    let east = small_bend.add_node([30.0 * angle.cos(), 30.0 * angle.sin()]);
    small_bend.add_segment(west, bend, 0).unwrap();
    small_bend.add_segment(bend, east, 0).unwrap();
    assert!(
        small_bend.junction_outline(bend).is_some(),
        "a 0.1 degree bend still needs a gap-filling patch"
    );
    assert!(small_bend.is_two_arm_bend(bend));

    let mut almost_straight = Roads::default();
    let west = almost_straight.add_node([-30.0, 0.0]);
    let bend = almost_straight.add_node([0.0, 0.0]);
    let angle = 0.001f32.to_radians();
    let east = almost_straight.add_node([30.0 * angle.cos(), 30.0 * angle.sin()]);
    almost_straight.add_segment(west, bend, 0).unwrap();
    almost_straight.add_segment(bend, east, 0).unwrap();
    assert!(
        almost_straight.junction_outline(bend).is_none(),
        "sub-threshold directional noise should not create a patch"
    );
}

#[test]
fn near_straight_join_does_not_trigger_long_sidewalk_runout() {
    let mut roads = Roads::default();
    let west = roads.add_node([-30.0, 0.0]);
    let bend = roads.add_node([0.0, 0.0]);
    let angle = 2.0f32.to_radians();
    let east = roads.add_node([30.0 * angle.cos(), 30.0 * angle.sin()]);
    let segment = roads.add_segment(west, bend, 0).unwrap();
    roads.add_segment(bend, east, 0).unwrap();
    let road_trim = roads.junction_trim_distance(bend, segment).unwrap();
    let sidewalk_trim = roads
        .junction_sidewalk_trim_distance(bend, segment, 0)
        .unwrap();
    assert!(
        (road_trim - sidewalk_trim).abs() < 1e-5,
        "shallow continuous bends should not consume long sidewalk run-outs"
    );
}

#[test]
fn shallow_two_arm_bend_is_distinguished_from_full_intersections() {
    let mut roads = Roads::default();
    let west = roads.add_node([-30.0, 0.0]);
    let bend = roads.add_node([0.0, 0.0]);
    let angle = 2.0f32.to_radians();
    let east = roads.add_node([30.0 * angle.cos(), 30.0 * angle.sin()]);
    roads.add_segment(west, bend, 0).unwrap();
    roads.add_segment(bend, east, 0).unwrap();
    assert!(roads.is_shallow_two_arm_bend(bend));
    let branch = roads.add_node([0.0, 30.0]);
    roads.add_segment(bend, branch, 0).unwrap();
    assert!(!roads.is_shallow_two_arm_bend(bend));
}

#[test]
fn junction_curb_foot_matches_each_approach_cross_section_endpoint() {
    let mut roads = Roads::default();
    let center = roads.add_node([0.0, 0.0]);
    let east = roads.add_node([40.0, 0.0]);
    let north = roads.add_node([0.0, 40.0]);
    let west = roads.add_node([-40.0, 0.0]);
    roads
        .add_curved_segment(center, east, 0, [15.0, 25.0], [30.0, 15.0])
        .unwrap();
    roads.add_segment(center, north, 0).unwrap();
    roads.add_segment(center, west, 0).unwrap();
    let terrain = Terrain::default_world();
    let (arms, _) = roads.solve_junction(center, Some(&terrain)).unwrap();
    let corners = roads.junction_corners(center, &terrain).unwrap();
    assert_eq!(corners.len(), arms.len());
    for (index, corner) in corners.iter().enumerate() {
        let a = &arms[index];
        let b = &arms[(index + 1) % arms.len()];
        let start = corner.curb_inner.first().unwrap();
        let end = corner.curb_inner.last().unwrap();
        let expected_from_frame = |arm: &Arm, offset: f32| {
            let segment = roads.get_segment(arm.seg).unwrap();
            let distance = if segment.a == center {
                arm.trim
            } else {
                segment.length - arm.trim
            };
            let (center_pos, _tangent, left, miter_scale) =
                roads.cross_section_frame(arm.seg, distance);
            let arm_left = if segment.a == center {
                left
            } else {
                mul(left, -1.0)
            };
            add(center_pos, mul(arm_left, offset * miter_scale))
        };
        let expected_start = expected_from_frame(a, a.curb_plus);
        let expected_end = expected_from_frame(b, -b.curb_minus);
        assert!((start[0] - expected_start[0]).abs() < 1e-4);
        assert!((start[2] - expected_start[1]).abs() < 1e-4);
        assert!((end[0] - expected_end[0]).abs() < 1e-4);
        assert!((end[2] - expected_end[1]).abs() < 1e-4);
    }
}

#[test]
fn shallow_sidewalk_return_stays_near_straight_and_finite() {
    let angle = 10.0f32.to_radians();
    let a = test_arm([0.0, 0.0], [1.0, 0.0]);
    let b = test_arm([0.0, 30.0], [angle.cos(), angle.sin()]);
    let curve = sidewalk_curve(&a, 3.0, &b, 3.0);
    assert_eq!(curve.len(), CORNER_STEPS + 1);
    assert!(curve.iter().flatten().all(|v| v.is_finite()));
    let chord = {
        let first = curve[0];
        let last = curve[curve.len() - 1];
        ((last[0] - first[0]).powi(2) + (last[2] - first[2]).powi(2)).sqrt()
    };
    let length: f32 = curve
        .windows(2)
        .map(|pair| ((pair[1][0] - pair[0][0]).powi(2) + (pair[1][2] - pair[0][2]).powi(2)).sqrt())
        .sum();
    assert!(chord > 1.0);
    assert!(
        length / chord < 1.10,
        "shallow return should remain close to a straight connector"
    );
}

#[test]
fn elongated_skew_x_returns_remain_finite_and_bounded() {
    // A skew X has four arms but its adjacent corner angles are not all
    // right angles. Exercise the long-sidewalk return independently of
    // the solver's compact-corner assumptions.
    let angles = [0.0f32, 165.0, 90.0, 345.0];
    let arms: Vec<Arm> = angles
        .iter()
        .map(|degrees| {
            let radians = degrees.to_radians();
            test_arm([0.0, 0.0], [radians.cos(), radians.sin()])
        })
        .collect();
    for i in 0..arms.len() {
        let curve = sidewalk_curve(&arms[i], 3.0, &arms[(i + 1) % arms.len()], 3.0);
        assert!(curve.iter().flatten().all(|value| value.is_finite()));
        assert_eq!(curve.len(), CORNER_STEPS + 1);
    }
}

#[test]
fn shallow_angle_trim_uses_full_width_runout_but_respects_segment_cap() {
    let requested = shallow_sidewalk_extra(3.5, 3.0, 10.0);
    let expected = 3.5 / (10.0f32.to_radians() * 0.5).tan();
    assert!((requested - expected).abs() < 1e-4);
    assert!(requested > 30.0);
    assert!(shallow_sidewalk_extra(3.5, 3.0, 25.0) < requested);
}

#[test]
fn shifted_sidewalk_arm_reuses_the_exact_curved_cross_section_frame() {
    let mut roads = Roads::default();
    let center = roads.add_node([0.0, 0.0]);
    let east = roads.add_node([40.0, 0.0]);
    let north = roads.add_node([0.0, 40.0]);
    roads
        .add_curved_segment(center, east, 0, [15.0, 25.0], [30.0, 15.0])
        .unwrap();
    roads.add_segment(center, north, 0).unwrap();
    let terrain = Terrain::default_world();
    let (arms, _) = roads.solve_junction(center, Some(&terrain)).unwrap();
    let arm = &arms[0];
    let shifted = shifted_arm_with_frame(&roads, &terrain, center, arm, 5.0);
    let segment = roads.get_segment(arm.seg).unwrap();
    let at_a = segment.a == center;
    let current_distance = if at_a {
        arm.trim
    } else {
        segment.length - arm.trim
    };
    let distance = (if at_a {
        current_distance + 5.0
    } else {
        current_distance - 5.0
    })
    .clamp(0.0, segment.length);
    let (expected_pos, tangent, left, scale) = roads.cross_section_frame(arm.seg, distance);
    let expected_dir = if at_a { tangent } else { mul(tangent, -1.0) };
    let expected_left = if at_a { left } else { mul(left, -1.0) };
    assert!((shifted.mouth[0] - expected_pos[0]).abs() < 1e-5);
    assert!((shifted.mouth[1] - expected_pos[1]).abs() < 1e-5);
    assert!((shifted.mouth_dir[0] - expected_dir[0]).abs() < 1e-5);
    assert!((shifted.mouth_dir[1] - expected_dir[1]).abs() < 1e-5);
    assert!((shifted.mouth_left[0] - expected_left[0]).abs() < 1e-5);
    assert!((shifted.mouth_left[1] - expected_left[1]).abs() < 1e-5);
    assert!((shifted.mouth_miter_scale - scale).abs() < 1e-5);
    assert!((shifted.height - roads.height_at_distance(arm.seg, distance, &terrain)).abs() < 1e-5);
}

#[test]
fn sidewalk_trim_shift_does_not_move_road_arm() {
    let arm = test_arm([4.0, 5.0], [1.0, 0.0]);
    let shifted = shifted_arm(&arm, 12.0);
    assert_eq!(arm.mouth, [4.0, 5.0]);
    assert_eq!(shifted.mouth, [16.0, 5.0]);
}

#[test]
fn intersection_and_hard_bend_curb_width_stays_uniform_at_apex() {
    let terrain = Terrain::default_world();
    let assert_uniform = |roads: &Roads, node: u32, label: &str| {
        let expected = roads.get_profile(0).unwrap().curb_width;
        let corners = roads.junction_corners(node, &terrain).unwrap();
        assert!(!corners.is_empty());
        for (ci, corner) in corners.iter().enumerate() {
            let mut min_w = f32::INFINITY;
            let mut max_w = 0.0f32;
            for i in 0..corner.curb_inner.len() {
                let a = corner.curb_inner[i];
                let b = corner.walk_inner[i];
                let w = ((b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
                min_w = min_w.min(w);
                max_w = max_w.max(w);
            }
            assert!(min_w>=expected*0.85 && max_w<=expected*1.15,
                    "{label} corner {ci}: curb width drifted at apex: min={min_w:.4} max={max_w:.4} expected={expected:.4}");
        }
    };

    let mut cross = Roads::default();
    let c = cross.add_node([0.0, 0.0]);
    for target in [[40.0, 0.0], [0.0, 40.0], [-40.0, 0.0], [0.0, -40.0]] {
        let n = cross.add_node(target);
        cross.add_segment(c, n, 0).unwrap();
    }
    assert_uniform(&cross, c, "4-arm 90deg");

    let mut bend = Roads::default();
    let west = bend.add_node([-40.0, 0.0]);
    let pivot = bend.add_node([0.0, 0.0]);
    let north = bend.add_node([0.0, 40.0]);
    bend.add_segment(west, pivot, 0).unwrap();
    bend.add_segment(pivot, north, 0).unwrap();
    assert_uniform(&bend, pivot, "90deg hard bend");

    let mut fork = Roads::default();
    let hub = fork.add_node([0.0, 0.0]);
    let main_w = fork.add_node([-50.0, 0.0]);
    let main_e = fork.add_node([50.0, 0.0]);
    let angle = 20.0f32.to_radians();
    let branch = fork.add_node([50.0 * angle.cos(), 50.0 * angle.sin()]);
    fork.add_segment(main_w, hub, 0).unwrap();
    let seg_e = fork.add_segment(hub, main_e, 0).unwrap();
    fork.add_segment(hub, branch, 0).unwrap();
    assert_uniform(&fork, hub, "20deg shallow fork");
    let corners = fork.junction_corners(hub, &terrain).unwrap();
    let seg_e_trim = fork.junction_sidewalk_trim_distance(hub, seg_e, 0).unwrap();
    assert!(
        corners
            .iter()
            .any(|corner| (corner.curb_start_v - seg_e_trim).abs() < 1e-3
                || (corner.curb_end_v - seg_e_trim).abs() < 1e-3),
        "shallow fork curb_start_v/curb_end_v must align with sidewalk trim distance"
    );
}

#[test]
fn mixed_curb_profiles_keep_junction_corners_and_surface_regions() {
    let mut roads = Roads::default();
    let mut alternate = roads.get_profile(0).unwrap().clone();
    alternate.name = "Raised concrete curb".into();
    alternate.surface = "concrete".into();
    alternate.curb_height = 0.3;
    alternate.curb_width = 0.24;
    let alternate_id = roads.add_profile(alternate).unwrap();

    let center = roads.add_node([0.0, 0.0]);
    let targets = [[40.0, 0.0], [0.0, 40.0], [-40.0, 0.0], [0.0, -40.0]];
    for (index, target) in targets.into_iter().enumerate() {
        let node = roads.add_node(target);
        roads
            .add_segment(center, node, if index % 2 == 0 { 0 } else { alternate_id })
            .unwrap();
    }

    let terrain = Terrain::default_world();
    let corners = roads.junction_corners(center, &terrain).unwrap();
    assert_eq!(corners.len(), 4);
    assert!(corners.iter().any(|corner| {
        (corner.curb_height - 0.15).abs() < 1e-4 && (corner.curb_height_end - 0.3).abs() < 1e-4
    }));
    assert!(corners.iter().all(|corner| {
        corner
            .curb_inner
            .iter()
            .flatten()
            .all(|value| value.is_finite())
            && corner
                .walk_inner
                .iter()
                .flatten()
                .all(|value| value.is_finite())
    }));

    let triangles = roads.junction_triangles(center, &terrain).unwrap();
    assert!(triangles
        .iter()
        .any(|triangle| triangle.surface == "asphalt"));
    assert!(triangles
        .iter()
        .any(|triangle| triangle.surface == "concrete"));
}

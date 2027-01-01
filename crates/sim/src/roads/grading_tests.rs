use super::*;
use crate::terrain::EditSource;
use crate::HEIGHT_UNIT;

/// Bumpy, sloping ground that is steeper than roads are allowed to be.
fn hills() -> Terrain {
    let mut terrain = Terrain::flat(128, 128, 2.0, 0);
    let mut cells = Vec::new();
    for y in 0..terrain.rows {
        for x in 0..terrain.cols {
            let (wx, wz) = (x as f32 * 2.0, y as f32 * 2.0);
            let height = 20.0 + 8.0 * (wx / 17.0).sin() * (wz / 23.0).cos() + wx * 0.05;
            cells.push((x, y, height / HEIGHT_UNIT));
        }
    }
    terrain.apply_edit(EditSource::PlayerBrush(1), &cells);
    terrain
}

/// A crossroads with one leg continuing through a plain node.
fn network() -> Roads {
    let mut roads = Roads::default();
    let center = roads.add_node([0.0, 0.0]);
    for end in [[-80.0, 0.0], [0.0, -80.0], [0.0, 80.0], [40.0, 0.0]] {
        let node = roads.add_node(end);
        roads.add_segment(center, node, 0).unwrap();
    }
    let far = roads.add_node([90.0, 30.0]);
    roads.add_segment(4, far, 0).unwrap();
    roads
}

fn carve(roads: &Roads, terrain: &mut Terrain) {
    crate::RoadGrader::default().sync(roads, terrain);
}

#[test]
fn incremental_grading_matches_grading_from_scratch() {
    let mut terrain = hills();
    let mut roads = network();
    let mut grader = crate::RoadGrader::default();
    grader.sync(&roads, &mut terrain);
    // Sits under the north road.
    let brush = [(64, 80, 900.0), (65, 80, 900.0)];
    let original = terrain.clone();
    let check = |roads: &Roads, terrain: &Terrain, brushed: bool| {
        let mut fresh = hills();
        if brushed {
            fresh.apply_edit(EditSource::PlayerBrush(2), &brush);
        }
        carve(roads, &mut fresh);
        assert_eq!(terrain.heights_vec(), fresh.heights_vec());
    };

    let a = roads.add_node([-90.0, 50.0]);
    let b = roads.add_node([-40.0, 90.0]);
    let added = roads.add_segment(a, b, 0).unwrap();
    grader.sync(&roads, &mut terrain);
    check(&roads, &terrain, false);

    terrain.apply_edit(EditSource::PlayerBrush(2), &brush);
    grader.sync(&roads, &mut terrain);
    check(&roads, &terrain, true);

    terrain.revert_source(EditSource::PlayerBrush(2));
    grader.sync(&roads, &mut terrain);
    check(&roads, &terrain, false);

    roads.delete_segment(added);
    grader.sync(&roads, &mut terrain);
    assert_eq!(terrain.heights_vec(), original.heights_vec());
}

#[test]
fn graded_terrain_never_rises_through_roads_or_junctions() {
    let mut terrain = hills();
    let roads = network();
    carve(&roads, &mut terrain);

    for segment in &roads.segments {
        let edge = roads
            .get_profile(segment.profile_id)
            .unwrap()
            .cross_section_on(0)
            .sidewalk_outer;
        for i in 0..=200 {
            let d = segment.length * i as f32 / 200.0;
            let height = roads.height_at_distance(segment.id, d, &terrain);
            let (center, _, left, _) = roads.cross_section_frame(segment.id, d);
            for j in -8..=8 {
                let lateral = edge * j as f32 / 8.0;
                let ground = terrain.height_at_mesh_surface(
                    center[0] + left[0] * lateral,
                    center[1] + left[1] * lateral,
                );
                assert!(
                    ground < height + 0.02,
                    "segment {} at {d} offset {lateral}: ground {ground}, road {height}",
                    segment.id
                );
            }
        }
    }

    let triangles = roads.junction_triangles(0, &terrain).unwrap();
    for triangle in triangles {
        let [a, b, c] = triangle.positions;
        for i in 0..=10 {
            for j in 0..=10 - i {
                let (u, v) = (i as f32 / 10.0, j as f32 / 10.0);
                let p = |k: usize| a[k] + (b[k] - a[k]) * u + (c[k] - a[k]) * v;
                let ground = terrain.height_at_mesh_surface(p(0), p(2));
                assert!(ground < p(1) + 0.02, "junction: {ground} above {}", p(1));
            }
        }
    }
}

#[test]
fn network_grades_stay_limited_and_continuous_through_nodes() {
    let terrain = hills();
    let roads = network();

    for node in &roads.nodes {
        let heights: Vec<f32> = roads
            .neighbors(node.id)
            .iter()
            .map(|&(_, id)| {
                let segment = roads.get_segment(id).unwrap();
                let d = if segment.a == node.id {
                    0.0
                } else {
                    segment.length
                };
                roads.height_at_distance(id, d, &terrain)
            })
            .collect();
        assert!(heights.windows(2).all(|h| (h[0] - h[1]).abs() < 1e-3));
    }
    for segment in &roads.segments {
        for pair in roads.profile(segment.id, &terrain, 1.0).windows(2) {
            let grade = (pair[1].1 - pair[0].1).abs() / (pair[1].0 - pair[0].0);
            assert!(grade <= FOLLOW_ROAD_MAX_GRADE + 0.002, "grade {grade}");
        }
    }
}

#[test]
fn grading_fills_hollows_without_moving_the_road() {
    let mut terrain = Terrain::flat(64, 64, 2.0, 200);
    let cells: Vec<_> = (30..=34)
        .flat_map(|x| (26..=38).map(move |y| (x, y, 160.0)))
        .collect();
    terrain.apply_edit(EditSource::PlayerBrush(1), &cells);
    let mut roads = Roads::default();
    let a = roads.add_node([-40.0, 0.0]);
    let b = roads.add_node([40.0, 0.0]);
    let id = roads.add_segment(a, b, 0).unwrap();
    let before = roads.profile(id, &terrain, 2.0);

    carve(&roads, &mut terrain);

    assert!(terrain.raw_at(32, 32) > 160.0, "hollow should be filled");
    assert_eq!(terrain.natural_raw_at(32, 32), 160.0);
    assert_eq!(roads.profile(id, &terrain, 2.0), before);
    carve(&Roads::default(), &mut terrain);
    assert_eq!(terrain.raw_at(32, 32), 160.0);
}

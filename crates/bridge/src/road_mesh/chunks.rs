//! Road meshes by square chunk: which ones changed, and the worker that
//! rebuilds them.

use std::collections::HashMap;

use sim::RoadProfile;

use super::*;

pub(crate) struct RoadMeshJob {
    pub(crate) revision: u64,
    pub(crate) roads: sim::Roads,
    pub(crate) terrain: sim::Terrain,
    pub(crate) known_signatures: HashMap<(i32, i32), u64>,
}

pub(crate) struct RoadMeshChunk {
    pub(crate) x: i32,
    pub(crate) z: i32,
    pub(crate) signature: u64,
    pub(crate) data: RoadMeshData,
}

pub(crate) struct RoadMeshResult {
    pub(crate) revision: u64,
    pub(crate) duration_ms: f64,
    pub(crate) chunks: Vec<RoadMeshChunk>,
    pub(crate) removed: Vec<(i32, i32)>,
}

pub(crate) const ROAD_RENDER_CHUNK_SIZE: f32 = 256.0;

pub(crate) fn road_chunk_key(pos: [f32; 2]) -> (i32, i32) {
    (
        (pos[0] / ROAD_RENDER_CHUNK_SIZE).floor() as i32,
        (pos[1] / ROAD_RENDER_CHUNK_SIZE).floor() as i32,
    )
}

pub(crate) fn hash_profile_input(
    profile: &RoadProfile,
    hasher: &mut std::collections::hash_map::DefaultHasher,
) {
    use std::hash::Hash;
    profile.id.hash(hasher);
    profile.width.to_bits().hash(hasher);
    profile.lanes.hash(hasher);
    profile.lane_count_on(0).hash(hasher);
    profile.lane_count_on(1).hash(hasher);
    profile.sidewalk_width_on(0).to_bits().hash(hasher);
    profile.sidewalk_width_on(1).to_bits().hash(hasher);
    profile.shoulder_width_on(0).to_bits().hash(hasher);
    profile.shoulder_width_on(1).to_bits().hash(hasher);
    profile.median_width.to_bits().hash(hasher);
    profile.curb_height.to_bits().hash(hasher);
    profile.curb_width.to_bits().hash(hasher);
    profile.terrain_blend_width.to_bits().hash(hasher);
    profile.terrain_offset.to_bits().hash(hasher);
    profile.surface.hash(hasher);
    profile.center_marking_style.hash(hasher);
    profile.center_marking_color.hash(hasher);
    profile.lane_marking_style.hash(hasher);
    profile.lane_marking_color.hash(hasher);
    profile.edge_marking_color.hash(hasher);
}

pub(crate) fn hash_segment_input(
    roads: &sim::Roads,
    segment_id: u32,
    hasher: &mut std::collections::hash_map::DefaultHasher,
) {
    use std::hash::Hash;
    let Some(segment) = roads.get_segment(segment_id) else {
        return;
    };
    segment.id.hash(hasher);
    segment.a.hash(hasher);
    segment.b.hash(hasher);
    segment.profile_id.hash(hasher);
    segment.length.to_bits().hash(hasher);
    match segment.elevation {
        sim::ElevationMode::Follow => 0u8.hash(hasher),
        sim::ElevationMode::Fixed { a, b } => {
            1u8.hash(hasher);
            a.to_bits().hash(hasher);
            b.to_bits().hash(hasher);
        }
    }
    match &segment.curve {
        None => 0u8.hash(hasher),
        Some(sim::CurveType::QuadraticBezier { ctrl }) => {
            1u8.hash(hasher);
            ctrl[0].to_bits().hash(hasher);
            ctrl[1].to_bits().hash(hasher);
        }
        Some(sim::CurveType::CubicBezier { ctrl_a, ctrl_b }) => {
            2u8.hash(hasher);
            for value in ctrl_a.iter().chain(ctrl_b.iter()) {
                value.to_bits().hash(hasher);
            }
        }
        Some(sim::CurveType::CircularArc { sweep_angle }) => {
            3u8.hash(hasher);
            sweep_angle.to_bits().hash(hasher);
        }
    }
    if let Some(node) = roads.get_node(segment.a) {
        node.pos[0].to_bits().hash(hasher);
        node.pos[1].to_bits().hash(hasher);
    }
    if let Some(node) = roads.get_node(segment.b) {
        node.pos[0].to_bits().hash(hasher);
        node.pos[1].to_bits().hash(hasher);
    }
    if let Some(profile) = roads.get_profile(segment.profile_id) {
        hash_profile_input(profile, hasher);
    }
}

pub(crate) fn hash_junction_input(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    node_id: u32,
    hasher: &mut std::collections::hash_map::DefaultHasher,
) {
    use std::hash::Hash;
    let Some(node) = roads.get_node(node_id) else {
        return;
    };
    let mut neighbors = roads.neighbors(node_id);
    neighbors.sort_by_key(|(_, segment_id)| *segment_id);
    neighbors.len().hash(hasher);
    if neighbors.len() < 2 {
        return;
    }
    node.id.hash(hasher);
    node.pos[0].to_bits().hash(hasher);
    node.pos[1].to_bits().hash(hasher);
    let mut radius = 8.0f32;
    let mut uses_terrain = false;
    for (_, segment_id) in neighbors {
        hash_segment_input(roads, segment_id, hasher);
        if let Some(segment) = roads.get_segment(segment_id) {
            uses_terrain |= matches!(segment.elevation, sim::ElevationMode::Follow);
            if let Some(profile) = roads.get_profile(segment.profile_id) {
                uses_terrain |= profile.terrain_blend_width > 0.0;
                radius = radius.max(
                    profile.width
                        + profile.sidewalk_width_on(0)
                        + profile.sidewalk_width_on(1)
                        + profile.shoulder_width_on(0)
                        + profile.shoulder_width_on(1)
                        + profile.terrain_blend_width,
                );
            }
        }
    }
    if uses_terrain {
        hash_terrain_region(
            terrain,
            [
                node.pos[0] - radius,
                node.pos[1] - radius,
                node.pos[0] + radius,
                node.pos[1] + radius,
            ],
            hasher,
        );
    }
}

pub(crate) fn hash_terrain_region(
    terrain: &sim::Terrain,
    bounds: [f32; 4],
    hasher: &mut std::collections::hash_map::DefaultHasher,
) {
    use std::hash::Hash;
    if bounds.iter().any(|value| !value.is_finite()) || !terrain.cell_size.is_finite() {
        return;
    }
    let extent = terrain.extent();
    let min_x = bounds[0].max(extent[0]);
    let min_y = bounds[1].max(extent[1]);
    let max_x = bounds[2].min(extent[2]);
    let max_y = bounds[3].min(extent[3]);
    if min_x > max_x || min_y > max_y {
        return;
    }
    let chunk_size = terrain.cell_size * sim::TERRAIN_CHUNK_CELLS as f32;
    if chunk_size <= 0.0 {
        return;
    }
    let first_x = ((min_x - terrain.origin[0]) / chunk_size).floor() as u32;
    let first_y = ((min_y - terrain.origin[1]) / chunk_size).floor() as u32;
    let last_x =
        (((max_x - terrain.origin[0]) / chunk_size).floor() as u32).min(terrain.chunks_x() - 1);
    let last_y =
        (((max_y - terrain.origin[1]) / chunk_size).floor() as u32).min(terrain.chunks_y() - 1);
    for cy in first_y..=last_y {
        for cx in first_x..=last_x {
            let index = (cy * terrain.chunks_x() + cx) as usize;
            (cx, cy, terrain.chunk_revision(index)).hash(hasher);
        }
    }
}

pub(crate) fn hash_segment_terrain(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    segment_id: u32,
    hasher: &mut std::collections::hash_map::DefaultHasher,
) {
    let Some(segment) = roads.get_segment(segment_id) else {
        return;
    };
    let Some(profile) = roads.get_profile(segment.profile_id) else {
        return;
    };
    if !matches!(segment.elevation, sim::ElevationMode::Follow)
        && profile.terrain_blend_width <= 0.0
    {
        return;
    }
    let radius = profile.width
        + profile.sidewalk_width_on(0)
        + profile.sidewalk_width_on(1)
        + profile.shoulder_width_on(0)
        + profile.shoulder_width_on(1)
        + profile.terrain_blend_width;
    let step = (terrain.cell_size * sim::TERRAIN_CHUNK_CELLS as f32 * 0.5).max(terrain.cell_size);
    let sample_count = (segment.length / step).ceil().max(1.0) as u32;
    for sample in 0..=sample_count {
        let distance = segment.length * sample as f32 / sample_count as f32;
        let center = roads.centerline_at(segment_id, distance).0;
        hash_terrain_region(
            terrain,
            [
                center[0] - radius,
                center[1] - radius,
                center[0] + radius,
                center[1] + radius,
            ],
            hasher,
        );
    }
}

pub(crate) fn road_chunk_signatures(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
) -> HashMap<(i32, i32), u64> {
    use std::hash::Hasher;
    let mut hashers: HashMap<(i32, i32), std::collections::hash_map::DefaultHasher> =
        HashMap::new();
    for segment in &roads.segments {
        let midpoint = roads.centerline_at(segment.id, segment.length * 0.5).0;
        let hasher = hashers.entry(road_chunk_key(midpoint)).or_default();
        hash_segment_input(roads, segment.id, hasher);
        hash_segment_terrain(roads, terrain, segment.id, hasher);
        // Endpoint topology affects segment trimming. A newly attached or
        // removed approach must dirty the owning segment chunk as well as the
        // chunk that owns the junction patch.
        hash_junction_input(roads, terrain, segment.a, hasher);
        hash_junction_input(roads, terrain, segment.b, hasher);
    }
    for node in &roads.nodes {
        if roads.neighbors(node.id).len() < 2 {
            continue;
        }
        let hasher = hashers.entry(road_chunk_key(node.pos)).or_default();
        hash_junction_input(roads, terrain, node.id, hasher);
    }
    hashers
        .into_iter()
        .map(|(key, hasher)| (key, hasher.finish()))
        .collect()
}

pub(crate) fn run_road_mesh_worker(
    requests: std::sync::mpsc::Receiver<RoadMeshJob>,
    results: std::sync::mpsc::SyncSender<RoadMeshResult>,
) {
    use std::sync::mpsc::TryRecvError;
    while let Ok(mut job) = requests.recv() {
        // Coalesce queued edits. The worker spends time only on the newest
        // complete graph snapshot available before generation starts.
        loop {
            match requests.try_recv() {
                Ok(newest) => job = newest,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let started = std::time::Instant::now();
        let signatures = road_chunk_signatures(&job.roads, &job.terrain);
        let mut removed: Vec<(i32, i32)> = job
            .known_signatures
            .keys()
            .filter(|key| !signatures.contains_key(key))
            .copied()
            .collect();
        removed.sort_unstable();
        let mut changed_keys: Vec<(i32, i32)> = signatures
            .iter()
            .filter_map(|(key, signature)| {
                (job.known_signatures.get(key) != Some(signature)).then_some(*key)
            })
            .collect();
        changed_keys.sort_unstable();
        let chunks = changed_keys
            .into_iter()
            .map(|(x, z)| RoadMeshChunk {
                x,
                z,
                signature: signatures[&(x, z)],
                data: build_road_mesh_data(&job.roads, &job.terrain, Some((x, z))),
            })
            .collect();
        let result = RoadMeshResult {
            revision: job.revision,
            duration_ms: started.elapsed().as_secs_f64() * 1000.0,
            chunks,
            removed,
        };
        if results.send(result).is_err() {
            return;
        }
    }
}

#[cfg(test)]
mod road_chunk_invalidation_tests {
    use super::*;

    #[test]
    fn disconnected_road_changes_only_its_owned_chunk_signature() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([10.0, 10.0]);
        let b = roads.add_node([30.0, 10.0]);
        roads.add_segment(a, b, 0).unwrap();
        let terrain = sim::Terrain::default_world();
        let before = road_chunk_signatures(&roads, &terrain);
        let original_key = road_chunk_key(roads.centerline_at(0, 10.0).0);

        let c = roads.add_node([1200.0, 1200.0]);
        let d = roads.add_node([1240.0, 1200.0]);
        roads.add_segment(c, d, 0).unwrap();
        let after = road_chunk_signatures(&roads, &terrain);
        let distant_key = road_chunk_key(roads.centerline_at(1, 20.0).0);

        assert_eq!(before.get(&original_key), after.get(&original_key));
        assert!(after.contains_key(&distant_key));
        assert_ne!(original_key, distant_key);
    }

    #[test]
    fn terrain_edit_invalidates_only_roads_using_the_edited_region() {
        let mut roads = sim::Roads::default();
        let west_a = roads.add_node([-220.0, 0.0]);
        let west_b = roads.add_node([-180.0, 0.0]);
        let east_a = roads.add_node([100.0, 0.0]);
        let east_b = roads.add_node([140.0, 0.0]);
        roads.add_segment(west_a, west_b, 0).unwrap();
        roads.add_segment(east_a, east_b, 0).unwrap();
        let mut terrain = sim::Terrain::default_world();
        let before = road_chunk_signatures(&roads, &terrain);
        let west_key = road_chunk_key([-200.0, 0.0]);
        let east_key = road_chunk_key([120.0, 0.0]);

        terrain.set_raw(156, 256, 100);
        let after = road_chunk_signatures(&roads, &terrain);

        assert_ne!(before.get(&west_key), after.get(&west_key));
        assert_eq!(before.get(&east_key), after.get(&east_key));
    }

    #[test]
    fn terrain_edits_do_not_invalidate_fixed_roads_without_a_terrain_blend() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([-220.0, 0.0]);
        let b = roads.add_node([-180.0, 0.0]);
        roads.add_segment(a, b, 0).unwrap();
        roads.segments[0].elevation = sim::ElevationMode::Fixed { a: 0.0, b: 0.0 };
        let mut profile = roads.get_profile(0).unwrap().clone();
        profile.terrain_blend_width = 0.0;
        roads.update_profile(0, profile).unwrap();
        let mut terrain = sim::Terrain::default_world();
        let before = road_chunk_signatures(&roads, &terrain);

        terrain.set_raw(156, 256, 100);
        let after = road_chunk_signatures(&roads, &terrain);

        assert_eq!(before, after);
    }

    #[test]
    fn terrain_edits_invalidate_fixed_roads_with_a_terrain_blend() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([-220.0, 0.0]);
        let b = roads.add_node([-180.0, 0.0]);
        roads.add_segment(a, b, 0).unwrap();
        roads.segments[0].elevation = sim::ElevationMode::Fixed { a: 0.0, b: 0.0 };
        let mut terrain = sim::Terrain::default_world();
        let before = road_chunk_signatures(&roads, &terrain);

        terrain.set_raw(156, 256, 100);
        let after = road_chunk_signatures(&roads, &terrain);

        assert_ne!(before, after);
    }

    #[test]
    fn adding_a_junction_arm_invalidates_existing_approach_chunks() {
        let mut roads = sim::Roads::default();
        let center = roads.add_node([10.0, 10.0]);
        let west = roads.add_node([-990.0, 10.0]);
        let north = roads.add_node([10.0, 1010.0]);
        roads.add_segment(center, west, 0).unwrap();
        roads.add_segment(center, north, 0).unwrap();
        let terrain = sim::Terrain::default_world();
        let before = road_chunk_signatures(&roads, &terrain);
        let west_key = road_chunk_key(roads.centerline_at(0, 500.0).0);

        let east = roads.add_node([1010.0, 10.0]);
        roads.add_segment(center, east, 0).unwrap();
        let after = road_chunk_signatures(&roads, &terrain);

        assert_ne!(
            before.get(&west_key),
            after.get(&west_key),
            "an added junction arm changes the old approach's trim/return"
        );
        assert!(after.contains_key(&road_chunk_key(roads.get_node(center).unwrap().pos)));
    }
}

#[cfg(test)]
mod road_chunk_build_tests {
    use super::*;

    #[test]
    fn filtered_chunk_build_omits_disconnected_distant_roads() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([0.0, 0.0]);
        let b = roads.add_node([50.0, 0.0]);
        roads.add_segment(a, b, 0).unwrap();
        let c = roads.add_node([1200.0, 0.0]);
        let d = roads.add_node([1250.0, 0.0]);
        roads.add_segment(c, d, 0).unwrap();
        let terrain = sim::Terrain::default_world();

        let near = build_road_mesh_data(&roads, &terrain, Some((0, 0)));
        let far = build_road_mesh_data(&roads, &terrain, Some((4, 0)));
        assert!(!near.asphalt_positions.is_empty());
        assert!(!far.asphalt_positions.is_empty());
        assert!(near.asphalt_positions.iter().all(|p| p.x < 256.0));
        assert!(far.asphalt_positions.iter().all(|p| p.x >= 1024.0));
    }
}

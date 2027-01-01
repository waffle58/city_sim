//! The shipped map's default roads: nothing pokes through them and the
//! highways leave the buildable square.

use std::path::Path;
use std::sync::Arc;

use crate::mapdata::MapData;
use crate::terrain::Terrain;
use crate::{Sim, Tunables};

/// The preset city the menu creates.
const PLAYABLE_M: f32 = 40_000.0;

fn city(playable_m: f32) -> Sim {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mapssources/presets/cape_flattery.csmap");
    let map = MapData::read(&path).unwrap();
    let cells = crate::mapimport::playable_cells(playable_m);
    let map = Arc::new(map);
    let terrain = Terrain::from_map(cells, crate::TERRAIN_CELL_SIZE, map.clone());
    Sim::new_world(3, Tunables::default(), terrain)
}

#[test]
fn default_roads_are_not_clipped_by_terrain() {
    let sim = city(PLAYABLE_M);
    let (roads, terrain) = (&sim.roads, &sim.terrain);
    assert!(!roads.segments.is_empty());
    let mut worst: std::collections::BTreeMap<String, (usize, usize, f32)> = Default::default();
    for segment in &roads.segments {
        let profile = roads.get_profile(segment.profile_id).unwrap();
        let edge = profile.cross_section_on(0).sidewalk_outer;
        let count = (segment.length / 1.0).ceil() as usize;
        let mut excess = f32::MIN;
        for i in 0..=count {
            let d = segment.length * i as f32 / count as f32;
            let height = roads.height_at_distance(segment.id, d, terrain);
            let (center, _, left, _) = roads.cross_section_frame(segment.id, d);
            for j in -8..=8 {
                let lateral = edge * j as f32 / 8.0;
                let ground = terrain.height_at_mesh_surface(
                    center[0] + left[0] * lateral,
                    center[1] + left[1] * lateral,
                );
                excess = excess.max(ground - height);
            }
        }
        let entry = worst
            .entry(profile.name.clone())
            .or_insert((0, 0, f32::MIN));
        entry.0 += 1;
        entry.1 += (excess > 0.02) as usize;
        entry.2 = entry.2.max(excess);
    }
    println!("segments, clipped, worst excess: {worst:?}");
    assert!(worst.values().all(|w| w.1 == 0), "{worst:?}");
}

#[test]
fn default_roads_reach_the_map_edge_as_one_network() {
    let sim = city(PLAYABLE_M);
    let (roads, [x0, z0, x1, z1]) = (&sim.roads, sim.terrain.extent());
    let exit = roads
        .nodes
        .iter()
        .find(|node| {
            let [x, z] = node.pos;
            (x - x0).min(x1 - x).min(z - z0).min(z1 - z) < 40.0
        })
        .expect("a default road leaves the map");
    let mut reached = std::collections::BTreeSet::from([exit.id]);
    let mut open = vec![exit.id];
    while let Some(node) = open.pop() {
        for (next, _) in roads.neighbors(node) {
            if reached.insert(next) {
                open.push(next);
            }
        }
    }
    assert_eq!(
        reached.len(),
        roads.nodes.len(),
        "roads cut off from the edge"
    );
}

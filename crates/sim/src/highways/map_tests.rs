//! The shipped map's default roads: nothing pokes through them and the
//! highways leave the buildable square.

use std::collections::BTreeSet;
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

/// Nodes reachable from `from`.
fn reached(roads: &crate::roads::Roads, from: u32) -> BTreeSet<u32> {
    let mut reached = BTreeSet::from([from]);
    let mut open = vec![from];
    while let Some(node) = open.pop() {
        for (next, _) in roads.neighbors(node) {
            if reached.insert(next) {
                open.push(next);
            }
        }
    }
    reached
}

#[test]
fn default_highways_join_up_and_leave_the_map_at_full_width() {
    let sim = city(PLAYABLE_M);
    let roads = &sim.roads;
    let exits: Vec<_> = roads
        .nodes
        .iter()
        .filter(|node| node.pos.iter().any(|v| v.abs() >= 19_979.9))
        .collect();
    for exit in &exits {
        let (_, segment) = roads.neighbors(exit.id)[0];
        let segment = roads.get_segment(segment).unwrap();
        let profile = roads.get_profile(segment.profile_id).unwrap();
        println!("exit {:?}: {} {}", exit.pos, profile.name, profile.lanes);
        assert_eq!((profile.lanes, profile.median_width), (4, 11.4));
    }
    assert_eq!(exits.len(), 2, "SR 112 and Hoko Ozette Road");
    let connections: Vec<_> = roads.outside_connections().collect();
    for c in &connections {
        println!("{c:?}");
        assert!(exits.iter().any(|exit| exit.id == c.node_id));
        assert_eq!((c.lanes_in, c.lanes_out), (2, 2));
        assert!(c.direction[0] > 0.0, "points out of the city");
        assert!(roads.dead_end(c.node_id, &sim.terrain).is_none(), "road goes on");
    }
    let mut routes: Vec<_> = connections.iter().map(|c| c.route).collect();
    routes.sort();
    assert_eq!(routes, ["Hoko Ozette Road", "State Highway 112"]);
    // Hoko Ozette Road meets SR 112 outside the square only.
    let parts = exits.iter().map(|exit| reached(roads, exit.id));
    let parts: Vec<_> = parts.collect();
    println!("{} segments, parts {:?}", roads.segments.len(), parts.iter().map(|p| p.len()).collect::<Vec<_>>());
    let all: BTreeSet<u32> = parts.iter().flatten().copied().collect();
    assert_eq!(all.len(), roads.nodes.len(), "roads cut off from the edge");
    // The forest valley road ends on SR 112 where that becomes divided.
    let meeting = roads
        .nodes
        .iter()
        .filter(|n| (n.pos[0] - 17_463.0).hypot(n.pos[1] + 5_713.0) < 8.0)
        .map(|n| roads.neighbors(n.id).len());
    assert_eq!(meeting.collect::<Vec<_>>(), [3]);
}

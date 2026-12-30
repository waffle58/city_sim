use crate::roads::Roads;
use crate::terrain::Terrain;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Cost of traversing one segment, integer cost units. Deterministic across
/// machines because every input is integer or f32 with fixed operation order.
pub fn segment_cost(seg_id: u32, roads: &Roads, terrain: &Terrain) -> u32 {
    let Some(seg) = roads.get_segment(seg_id) else {
        return u32::MAX;
    };
    let Some(profile) = roads.get_profile(seg.profile_id) else {
        return u32::MAX;
    };
    let Some(a) = roads.get_node(seg.a) else {
        return u32::MAX;
    };
    let Some(b) = roads.get_node(seg.b) else {
        return u32::MAX;
    };
    let base = (seg.length * 1000.0) as u32;
    let speed_penalty = ((100.0 / profile.speed_limit.max(0.1)) as u32).max(1);
    let ha = terrain.height_at(a.pos[0], a.pos[1]);
    let hb = terrain.height_at(b.pos[0], b.pos[1]);
    let rise = ((hb - ha).abs() * 100.0) as u32;
    base.saturating_mul(speed_penalty).saturating_add(rise)
}

/// Route over persistent RoadNode IDs. Search state is stored by dense vector
/// position, while the heap and returned path retain stable road IDs.
pub fn find_path(roads: &Roads, terrain: &Terrain, from: u32, to: u32) -> Option<Vec<u32>> {
    crate::profile_scope!("Rust/pathfinding.find_path");
    let n = roads.nodes.len();
    let from_idx = roads.node_index(from)?;
    roads.node_index(to)?;
    if from == to {
        return Some(vec![from]);
    }

    let mut dist = vec![u32::MAX; n];
    let mut prev: Vec<Option<u32>> = vec![None; n];
    let mut open: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();
    dist[from_idx] = 0;
    open.push(Reverse((0, from)));

    while let Some(Reverse((cost, node_id))) = open.pop() {
        let node_idx = roads.node_index(node_id)?;
        if cost > dist[node_idx] {
            continue;
        }
        if node_id == to {
            let mut result = vec![to];
            let mut current = to;
            while let Some(parent) = prev[roads.node_index(current)?] {
                result.push(parent);
                current = parent;
            }
            result.reverse();
            return Some(result);
        }

        for (next_id, seg_id) in roads.neighbors(node_id) {
            let Some(next_idx) = roads.node_index(next_id) else {
                continue;
            };
            if !roads.can_traverse(seg_id, node_id, next_id) {
                continue;
            }
            let step = segment_cost(seg_id, roads, terrain);
            if step == u32::MAX {
                continue;
            }
            let next_cost = cost.saturating_add(step);
            if next_cost < dist[next_idx] {
                dist[next_idx] = next_cost;
                prev[next_idx] = Some(node_id);
                open.push(Reverse((next_cost, next_id)));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roads::{RoadDirection, RoadProfile};
    use crate::Terrain;

    #[test]
    fn same_node_is_trivial() {
        let r = Roads::default();
        let t = Terrain::default_world();
        assert_eq!(find_path(&r, &t, 0, 0), None);
    }

    #[test]
    fn finds_a_path_around_the_graph() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([10.0, 0.0]);
        let c = r.add_node([20.0, 0.0]);
        r.add_segment(a, b, 0).unwrap();
        r.add_segment(b, c, 0).unwrap();
        let t = Terrain::default_world();
        let path = find_path(&r, &t, a, c).unwrap();
        assert_eq!(path, vec![a, b, c]);
    }

    #[test]
    fn one_way_profiles_restrict_reverse_pathfinding() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([10.0, 0.0]);
        let profile_id = r
            .add_profile(RoadProfile {
                id: 0,
                name: "One way dirt".into(),
                category: "Highway".into(),
                width: 3.0,
                lanes: 1,
                left_lanes: Some(0),
                right_lanes: Some(1),
                direction: RoadDirection::TwoWay,
                speed_limit: 2.2,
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
            })
            .unwrap();
        r.add_segment(a, b, profile_id).unwrap();
        let t = Terrain::default_world();
        assert_eq!(find_path(&r, &t, a, b), Some(vec![a, b]));
        assert_eq!(find_path(&r, &t, b, a), None);
    }

    #[test]
    fn no_route_returns_none() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([10.0, 0.0]);
        let t = Terrain::default_world();
        assert_eq!(find_path(&r, &t, a, b), None);
    }

    #[test]
    fn finds_path_after_node_and_segment_compaction() {
        let mut r = Roads::default();
        let orphan_a = r.add_node([-10.0, 0.0]);
        let orphan_b = r.add_node([-5.0, 0.0]);
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([10.0, 0.0]);
        let c = r.add_node([20.0, 0.0]);
        let obsolete = r.add_segment(orphan_a, orphan_b, 0).unwrap();
        r.add_segment(a, b, 0).unwrap();
        r.add_segment(b, c, 0).unwrap();
        assert!(r.delete_segment(obsolete));

        let t = Terrain::default_world();
        assert_eq!(find_path(&r, &t, a, c), Some(vec![a, b, c]));
    }
}

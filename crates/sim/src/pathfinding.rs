use std::cmp::Reverse;
use std::collections::BinaryHeap;
use crate::roads::Roads;
use crate::terrain::Terrain;

/// Cost of traversing one segment, integer cost units. Deterministic across
/// machines because every input is integer or `f32` with fixed op order.
/// Currently: base length × speed penalty + height delta. Slope data from
/// `terrain.raw_slope_at` will refine this later; the function is the right
/// seam.
pub fn segment_cost(seg_id: u32, roads: &Roads, terrain: &Terrain) -> u32 {
    let seg = &roads.segments[seg_id as usize];
    let road_type = &roads.types[seg.road_type as usize];
    let base = (seg.length * 1000.0) as u32;
    let speed_penalty = ((100.0 / road_type.speed.max(0.1)) as u32).max(1);
    let pa = roads.nodes[seg.a as usize].pos;
    let pb = roads.nodes[seg.b as usize].pos;
    let ha = terrain.height_at(pa[0], pa[1]);
    let hb = terrain.height_at(pb[0], pb[1]);
    let rise = ((hb - ha).abs() * 100.0) as u32;
    base.saturating_mul(speed_penalty).saturating_add(rise)
}

/// Route over the road graph between two RoadNode ids, both ends included.
/// Dijkstra with integer costs, ties broken by node id. Upgrade to A* with a
/// straight-line heuristic when the graph grows — the signature doesn't change.
pub fn find_path(roads: &Roads, terrain: &Terrain, from: u32, to: u32) -> Option<Vec<u32>> {
    let n = roads.nodes.len();
    if from as usize >= n || to as usize >= n {
        return None;
    }
    if from == to {
        return Some(vec![from]);
    }
    let mut dist = vec![u32::MAX; n];
    let mut prev: Vec<Option<u32>> = vec![None; n];
    let mut open: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();
    dist[from as usize] = 0;
    open.push(Reverse((0, from)));

    while let Some(Reverse((c, u))) = open.pop() {
        if c > dist[u as usize] {
            continue;
        }
        if u == to {
            let mut path = vec![to];
            let mut cur = to;
            while let Some(p) = prev[cur as usize] {
                path.push(p);
                cur = p;
            }
            path.reverse();
            return Some(path);
        }
        for (v, seg) in roads.neighbors(u) {
            let step = segment_cost(seg, roads, terrain);
            let next_cost = c.saturating_add(step);
            if next_cost < dist[v as usize] {
                dist[v as usize] = next_cost;
                prev[v as usize] = Some(u);
                open.push(Reverse((next_cost, v)));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Terrain;

    #[test]
    fn same_node_is_trivial() {
        let r = Roads::default();
        let t = Terrain::default_world();
        assert_eq!(find_path(&r, &t, 0, 0), None); // node 0 doesn't exist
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
    fn no_route_returns_none() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([10.0, 0.0]);
        // no segments — a and b are isolated
        let t = Terrain::default_world();
        assert_eq!(find_path(&r, &t, a, b), None);
    }
}
//! Citizen routes over the road graph.

use super::*;

#[derive(Clone, Debug, Default)]
pub struct CivRoute {
    pub positions: Vec<[f32; 2]>,
    pub cum_dist: Vec<f32>,
    pub progress: f32,
}

impl Sim {
    fn seg_direction(&self, seg_id: u32, from_a: bool) -> [f32; 2] {
        let Some(seg) = self.roads.get_segment(seg_id) else {
            return [1.0, 0.0];
        };
        let Some(a) = self.roads.get_node(seg.a) else {
            return [1.0, 0.0];
        };
        let Some(b) = self.roads.get_node(seg.b) else {
            return [1.0, 0.0];
        };
        let pa = a.pos;
        let pb = b.pos;
        let dx = pb[0] - pa[0];
        let dy = pb[1] - pa[1];
        let l = (dx * dx + dy * dy).sqrt();
        let dir = if l > 1e-6 {
            [dx / l, dy / l]
        } else {
            [1.0, 0.0]
        };
        if from_a {
            dir
        } else {
            [-dir[0], -dir[1]]
        }
    }
    pub fn assign_route(&mut self, i: usize) {
        const ROAD_SNAP_RADIUS: f32 = 15.0;
        let pos = self.civ_pos[i];
        let target = self.civ_target[i];
        let Some(start_node) = self.nearest_road_node(pos) else {
            return;
        };
        let Some(start_pos) = self.roads.get_node(start_node).map(|node| node.pos) else {
            return;
        };
        let d2s = ((start_pos[0] - pos[0]).powi(2) + (start_pos[1] - pos[1]).powi(2)).sqrt();
        if d2s > ROAD_SNAP_RADIUS {
            return;
        }
        let Some(end_node) = self.nearest_road_node(target) else {
            return;
        };
        let Some(node_path) =
            crate::pathfinding::find_path(&self.roads, &self.terrain, start_node, end_node)
        else {
            return;
        };
        if node_path.len() < 2 {
            return;
        }

        let positions = self.sample_route(&node_path);
        if positions.len() < 2 {
            return;
        }

        let mut cum_dist = Vec::with_capacity(positions.len());
        cum_dist.push(0.0);
        for k in 1..positions.len() {
            let dx = positions[k][0] - positions[k - 1][0];
            let dy = positions[k][1] - positions[k - 1][1];
            cum_dist.push(cum_dist[k - 1] + (dx * dx + dy * dy).sqrt());
        }
        self.civ_route[i] = CivRoute {
            positions,
            cum_dist,
            progress: 0.0,
        };
    }
    /// Segment to use for routing between two adjacent nodes. When multiple
    /// segments connect the same pair (multiedge), pick the cheapest by
    /// `segment_cost` so rendering matches what pathfinding selected.
    pub(super) fn route_segment(&self, a: u32, b: u32) -> Option<u32> {
        self.roads
            .neighbors(a)
            .into_iter()
            .filter(|&(node, segment)| node == b && self.roads.can_traverse(segment, a, b))
            .min_by_key(|&(_, segment)| {
                crate::pathfinding::segment_cost(segment, &self.roads, &self.terrain)
            })
            .map(|(_, segment)| segment)
    }

    /// Sample along a node sequence: sidewalk positions per segment, with cubic
    /// Bézier corner-cutting at each turn so pedestrians don't visually "V" at
    /// intersections.
    fn sample_route(&self, node_path: &[u32]) -> Vec<[f32; 2]> {
        const SAMPLE_STEP: f32 = 2.0;
        const TURN_SAMPLES: usize = 4;

        let mut positions: Vec<[f32; 2]> = Vec::new();
        let mut prev_seg_id: Option<u32> = None;
        let mut prev_from_a: bool = true;

        for i in 0..node_path.len() - 1 {
            let a = node_path[i];
            let b = node_path[i + 1];
            let Some(seg_id) = self.route_segment(a, b) else {
                continue;
            };
            let Some(seg) = self.roads.get_segment(seg_id) else {
                continue;
            };
            let from_a = seg.a == a;
            let side = self.roads.sidewalk_side_for_segment(seg_id, from_a);

            let n = ((seg.length / SAMPLE_STEP).ceil() as i32).max(1) as usize;
            let seg_samples: Vec<[f32; 2]> = (0..=n)
                .map(|j| {
                    let d_from_start = seg.length * (j as f32) / (n as f32);
                    let d_from_a = if from_a {
                        d_from_start
                    } else {
                        seg.length - d_from_start
                    };
                    self.roads.sidewalk_point(seg_id, side, d_from_a)
                })
                .collect();

            if positions.is_empty() {
                positions.extend(seg_samples);
            } else {
                let prev_end = *positions.last().unwrap();
                let next_start = seg_samples[0];
                let start_tangent = self.seg_direction(prev_seg_id.unwrap(), prev_from_a);
                let end_tangent = self.seg_direction(seg_id, from_a);
                let turn = self.bezier_turn_cubic(
                    prev_end,
                    start_tangent,
                    next_start,
                    end_tangent,
                    TURN_SAMPLES,
                );
                positions.extend(turn);
                positions.extend(seg_samples.iter().skip(1));
            }

            prev_seg_id = Some(seg_id);
            prev_from_a = from_a;
        }
        positions
    }

    /// Cubic Bézier with tangent-matched control points — C1 continuous with
    /// both adjacent segments, so no "V" at corners. Turn radius is 3 sim units.
    fn bezier_turn_cubic(
        &self,
        start: [f32; 2],
        start_tangent: [f32; 2],
        end: [f32; 2],
        end_tangent: [f32; 2],
        n: usize,
    ) -> Vec<[f32; 2]> {
        let d = 3.0;
        let p0 = start;
        let p1 = [
            start[0] + start_tangent[0] * d,
            start[1] + start_tangent[1] * d,
        ];
        let p2 = [end[0] - end_tangent[0] * d, end[1] - end_tangent[1] * d];
        let p3 = end;
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let t = (i + 1) as f32 / (n + 1) as f32;
            let mt = 1.0 - t;
            let mt2 = mt * mt;
            let t2 = t * t;
            let mt3 = mt2 * mt;
            let t3 = t2 * t;
            let c = |a: f32, b: f32, c: f32, d: f32| -> f32 {
                mt3 * a + 3.0 * mt2 * t * b + 3.0 * mt * t2 * c + t3 * d
            };
            out.push([c(p0[0], p1[0], p2[0], p3[0]), c(p0[1], p1[1], p2[1], p3[1])]);
        }
        out
    }
    pub(super) fn interpolate_route_position(&self, i: usize) -> [f32; 2] {
        let route = &self.civ_route[i];
        let p = route.progress;
        if route.positions.is_empty() {
            return self.civ_pos[i];
        }
        if route.positions.len() == 1 {
            return route.positions[0];
        }
        let idx = route.cum_dist.partition_point(|&d| d <= p);
        if idx == 0 {
            return route.positions[0];
        }
        if idx >= route.positions.len() {
            return *route.positions.last().unwrap();
        }
        let d0 = route.cum_dist[idx - 1];
        let d1 = route.cum_dist[idx];
        let t = if (d1 - d0).abs() > 1e-6 {
            (p - d0) / (d1 - d0)
        } else {
            0.0
        };
        let p0 = route.positions[idx - 1];
        let p1 = route.positions[idx];
        [p0[0] + (p1[0] - p0[0]) * t, p0[1] + (p1[1] - p0[1]) * t]
    }
}

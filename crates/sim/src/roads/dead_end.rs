//! Turnarounds where a road stops. They are derived from node degree rather than
//! stored, so extending the road removes them automatically.

use std::f32::consts::PI;

use super::Roads;
use crate::junction::{LaneConnection, Turn};
use crate::terrain::Terrain;

const TURN_STEPS: usize = 24;

/// Local frame of a road end. Lateral offsets use the segment's left normal, so
/// they match the offsets of its cross-section.
#[derive(Clone, Copy, Debug)]
pub struct DeadEnd {
    pub node_id: u32,
    pub segment_id: u32,
    /// Distance along the segment at which the node sits.
    pub distance: f32,
    pub position: [f32; 2],
    /// Unit vector pointing out past the end of the road.
    pub forward: [f32; 2],
    pub left: [f32; 2],
    pub height: f32,
}

impl DeadEnd {
    /// Half circle beyond the end of the road, joining one lateral offset to
    /// another.
    pub fn arc(&self, from_lateral: f32, to_lateral: f32) -> Vec<[f32; 3]> {
        let center = (from_lateral + to_lateral) * 0.5;
        let radius = (from_lateral - to_lateral) * 0.5;
        (0..=TURN_STEPS)
            .map(|step| {
                let (sin, cos) = (PI * step as f32 / TURN_STEPS as f32).sin_cos();
                let lateral = center + radius * cos;
                let ahead = radius.abs() * sin;
                [
                    self.position[0] + self.left[0] * lateral + self.forward[0] * ahead,
                    self.height,
                    self.position[1] + self.left[1] * lateral + self.forward[1] * ahead,
                ]
            })
            .collect()
    }
}

impl Roads {
    pub fn dead_end(&self, node_id: u32, terrain: &Terrain) -> Option<DeadEnd> {
        let segment_id = match self.adjacency.get(self.node_index(node_id)?)?.as_slice() {
            [only] => *only,
            _ => return None,
        };
        let segment = self.get_segment(segment_id)?;
        if segment.length <= 1e-3 || segment.a == segment.b {
            return None;
        }
        let at_a = segment.a == node_id;
        let distance = if at_a { 0.0 } else { segment.length };
        let (position, tangent) = self.centerline_at(segment_id, distance);
        let sign = if at_a { -1.0 } else { 1.0 };
        Some(DeadEnd {
            node_id,
            segment_id,
            distance,
            position,
            forward: [tangent[0] * sign, tangent[1] * sign],
            left: [-tangent[1], tangent[0]],
            height: self.height_at_distance(segment_id, distance, terrain),
        })
    }

    /// U-turns from each arriving lane to a departing lane. Empty for one-way
    /// roads and for nodes that are not dead ends.
    pub fn dead_end_lane_connections(
        &self,
        node_id: u32,
        terrain: &Terrain,
    ) -> Vec<LaneConnection> {
        let Some(end) = self.dead_end(node_id, terrain) else {
            return Vec::new();
        };
        let Some(profile) = self
            .get_segment(end.segment_id)
            .and_then(|segment| self.get_profile(segment.profile_id))
        else {
            return Vec::new();
        };
        // Right-hand traffic: A->B travel uses side 1.
        let incoming: u8 = if end.distance > 0.0 { 1 } else { 0 };
        let outgoing = 1 - incoming;
        let (in_count, out_count) = (
            profile.lane_count_on(incoming),
            profile.lane_count_on(outgoing),
        );
        if out_count == 0 {
            return Vec::new();
        }
        let width = profile.lane_width();
        let lateral =
            |side: u8, lane: u8| (lane as f32 + 0.5) * width * if side == 0 { 1.0 } else { -1.0 };
        let global = |side: u8, lane: u8| {
            if side == 0 {
                lane
            } else {
                profile.lane_count_on(0) + lane
            }
        };
        (0..in_count)
            .map(|lane| {
                let exit = lane.min(out_count - 1);
                LaneConnection {
                    from_segment: end.segment_id,
                    from_lane: global(incoming, lane),
                    to_segment: end.segment_id,
                    to_lane: global(outgoing, exit),
                    turn: Turn::UTurn,
                    points: end.arc(lateral(incoming, lane), lateral(outgoing, exit)),
                }
            })
            .collect()
    }

    /// Walking line from the left sidewalk around the end to the right one.
    pub fn dead_end_sidewalk_loop(&self, node_id: u32, terrain: &Terrain) -> Option<Vec<[f32; 3]>> {
        let end = self.dead_end(node_id, terrain)?;
        let profile = self.get_profile(self.get_segment(end.segment_id)?.profile_id)?;
        if profile.sidewalk_width_on(0) <= 0.01 || profile.sidewalk_width_on(1) <= 0.01 {
            return None;
        }
        let middle = |side: u8| {
            let section = profile.cross_section_on(side);
            section.shoulder_outer + section.sign * profile.sidewalk_width_on(side) * 0.5
        };
        Some(end.arc(middle(0), middle(1)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dead_end_turns_lanes_around_until_the_road_is_extended() {
        let mut roads = Roads::default();
        let terrain = Terrain::flat(64, 64, 2.0, 0);
        let a = roads.add_node([-20.0, 0.0]);
        let b = roads.add_node([20.0, 0.0]);
        roads.add_segment(a, b, 0).unwrap();
        roads.rebuild_adjacency();

        for (node, x) in [(a, -20.0), (b, 20.0)] {
            let turns = roads.dead_end_lane_connections(node, &terrain);
            assert_eq!(turns.len(), 1);
            assert_eq!(turns[0].turn, Turn::UTurn);
            assert_ne!(turns[0].from_lane, turns[0].to_lane);
            // The turn starts on the arriving lane and bulges past the node.
            let start = turns[0].points[0];
            let expected = roads.lane_point(
                turns[0].from_segment,
                turns[0].from_lane,
                roads.dead_end(node, &terrain).unwrap().distance,
            );
            assert!((start[0] - expected[0]).abs() < 1e-3);
            assert!((start[2] - expected[1]).abs() < 1e-3);
            assert!(turns[0].points[TURN_STEPS / 2][0].abs() > f32::abs(x));
            assert!(roads.dead_end_sidewalk_loop(node, &terrain).is_some());
        }

        let c = roads.add_node([40.0, 0.0]);
        roads.add_segment(b, c, 0).unwrap();
        roads.rebuild_adjacency();
        assert!(roads.dead_end(b, &terrain).is_none());
        assert!(roads.dead_end(c, &terrain).is_some());
    }
}

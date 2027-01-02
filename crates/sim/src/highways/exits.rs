//! Where the map's highways leave the city. The places come from the map, both in
//! a new city and after loading; the node and lanes are looked up in the road
//! graph, so bulldozing, rebuilding and undo need no upkeep.

use super::{designate, owns, plan, with_crossings};
use crate::mapdata::MapRoad;
use crate::roads::{RoadProfile, Roads};

/// A road node this close to an exit continues outside.
const REACH_M: f32 = 1.0;

#[derive(Clone, Debug)]
pub(crate) struct Exit {
    route: String,
    position: [f32; 3],
    direction: [f32; 2],
}

/// A city road that carries on past the edge of the city.
#[derive(Clone, Copy, Debug)]
pub struct OutsideConnection<'a> {
    pub id: u32,
    pub node_id: u32,
    pub route: &'a str,
    pub position: [f32; 3],
    /// Unit vector out of the city.
    pub direction: [f32; 2],
    /// Lanes into and out of the city.
    pub lanes_in: u8,
    pub lanes_out: u8,
}

/// Finds the exits again. Cities without the map's highways have none.
pub(crate) fn refresh(roads: &mut Roads, map_roads: &[MapRoad], half: [f32; 2]) {
    roads.exits.clear();
    if !roads.map_highways {
        return;
    }
    for road in map_roads.iter().filter(|road| designate::is_highway(road)) {
        for three in with_crossings(half, &road.points).windows(3) {
            let (before, at, after) = (three[0], three[1], three[2]);
            let (inner, outer) = match (owns(half, before, at), owns(half, at, after)) {
                (true, false) => (at, after),
                (false, true) => (at, before),
                _ => continue,
            };
            let (a, b) = (plan(inner), plan(outer));
            let length = super::distance(a, b).max(1e-4);
            roads.exits.push(Exit {
                route: road.name.clone(),
                position: at,
                direction: [(b[0] - a[0]) / length, (b[1] - a[1]) / length],
            });
        }
    }
}

impl Roads {
    /// Whether the road at this node carries on outside the city.
    pub fn is_exit(&self, node_id: u32) -> bool {
        self.get_node(node_id)
            .is_some_and(|node| self.exits.iter().any(|exit| exit.reaches(node.pos)))
    }

    /// Every exit that a city road reaches.
    pub fn outside_connections(&self) -> impl Iterator<Item = OutsideConnection<'_>> {
        self.exits.iter().enumerate().filter_map(|(id, exit)| {
            let (node_id, segment) = self
                .segments
                .iter()
                .flat_map(|segment| [(segment.a, segment), (segment.b, segment)])
                .find(|&(node, _)| self.get_node(node).is_some_and(|n| exit.reaches(n.pos)))?;
            let profile = self.get_profile(segment.profile_id)?;
            let leaving = RoadProfile::travel_side(segment.b == node_id);
            Some(OutsideConnection {
                id: id as u32,
                node_id,
                route: &exit.route,
                position: exit.position,
                direction: exit.direction,
                lanes_in: profile.lane_count_on(1 - leaving),
                lanes_out: profile.lane_count_on(leaving),
            })
        })
    }
}

impl Exit {
    fn reaches(&self, p: [f32; 2]) -> bool {
        super::distance(p, plan(self.position)) < REACH_M
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapdata::RoadClass;
    use crate::terrain::Terrain;

    #[test]
    fn a_rebuilt_road_connects_again() {
        let map = [MapRoad {
            name: "State Highway 112".into(),
            class: RoadClass::Secondary,
            is_bridge: false,
            width: 8.7,
            points: (0..=20).map(|i| [i as f32 * 50.0, 5.0, 0.0]).collect(),
        }];
        let mut roads = Roads::default();
        super::super::spawn(&mut roads, &map, [800.0, 800.0]);
        let terrain = Terrain::flat(64, 64, 2.0, 0);
        let found: Vec<_> = roads.outside_connections().collect();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].position[0], found[0].direction), (780.0, [1.0, 0.0]));
        assert_eq!((found[0].lanes_in, found[0].lanes_out), (1, 1));
        let node = found[0].node_id;
        assert!(roads.dead_end(node, &terrain).is_none());

        let last = roads.segments.iter().find(|s| s.a == node || s.b == node);
        let (segment, other) = last.map(|s| (s.id, s.a + s.b - node)).unwrap();
        roads.delete_segment(segment);
        assert_eq!(roads.outside_connections().count(), 0);

        let again = roads.add_node([780.0, 0.0]);
        // Drawn from the edge inwards this time.
        roads.add_segment(again, other, 0).unwrap();
        let found: Vec<_> = roads.outside_connections().collect();
        assert_eq!((found.len(), found[0].node_id), (1, again));
    }
}

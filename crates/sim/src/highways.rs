//! The map's highways as real, editable roads in a new city.
//!
//! Segments take their heights from the map road (`ElevationMode::Fixed`), so
//! they sit on the bed the ground already has, grade nothing and cross rivers
//! on the map's own bridges.

pub(crate) mod start;

use std::collections::HashMap;

use crate::mapdata::MapRoad;
use crate::roads::{ElevationMode, RoadProfile, Roads};

/// Longest segment, and how far the curve may stray from the surveyed line.
const MAX_LENGTH_M: f32 = 96.0;
const PLAN_ERROR_M: f32 = 0.5;
const HEIGHT_ERROR_M: f32 = 0.07;
/// Keeps nodes this far inside the edge of the buildable square.
const EDGE_M: f32 = 20.0;

/// Whether `point` of a highway belongs to the city when it has these bounds;
/// outside it the map keeps drawing the road as scenery.
pub fn inside(half: [f32; 2], point: [f32; 3]) -> bool {
    point[0].abs() < half[0] - EDGE_M && point[2].abs() < half[1] - EDGE_M
}

/// Washington two-lane highway: 11 ft lanes, gravel shoulders, no sidewalks.
fn profile(template: &RoadProfile) -> RoadProfile {
    RoadProfile {
        name: "State Highway".into(),
        category: "Highway".into(),
        width: 8.7,
        lanes: 2,
        speed_limit: 22.0,
        sidewalk_width: 0.0,
        shoulder_width: 1.0,
        terrain_blend_width: 1.5,
        curb_height: 0.0,
        curb_width: 0.0,
        ..template.clone()
    }
}

type Bezier = [[f32; 2]; 4];

fn bezier(b: &Bezier, t: f32) -> [f32; 2] {
    let u = 1.0 - t;
    let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
    [0, 1].map(|k| (0..4).map(|i| w[i] * b[i][k]).sum())
}

fn plan(p: [f32; 3]) -> [f32; 2] {
    [p[0], p[2]]
}

fn distance(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The curve from point `i` to point `j`, following the line's direction at
/// both ends, and whether it stays close to every point between.
fn fit(points: &[[f32; 3]], i: usize, j: usize) -> (Bezier, bool) {
    let last = points.len() - 1;
    let direction = |k: usize| {
        let (a, b) = (
            plan(points[k.saturating_sub(1)]),
            plan(points[(k + 1).min(last)]),
        );
        let length = distance(a, b).max(1e-4);
        [(b[0] - a[0]) / length, (b[1] - a[1]) / length]
    };
    let (a, b) = (plan(points[i]), plan(points[j]));
    let reach = distance(a, b) / 3.0;
    let (from, to) = (direction(i), direction(j));
    let curve = [
        a,
        [a[0] + from[0] * reach, a[1] + from[1] * reach],
        [b[0] - to[0] * reach, b[1] - to[1] * reach],
        b,
    ];
    let mut along = vec![0.0f32];
    for k in i + 1..=j {
        along.push(along.last().unwrap() + distance(plan(points[k - 1]), plan(points[k])));
    }
    let length = along[j - i].max(1e-4);
    let samples: Vec<[f32; 2]> = (0..=32).map(|s| bezier(&curve, s as f32 / 32.0)).collect();
    let close = (i + 1..j).all(|k| {
        let grade = points[i][1] + (points[j][1] - points[i][1]) * along[k - i] / length;
        let off = samples
            .windows(2)
            .map(|s| segment_distance(plan(points[k]), s[0], s[1]))
            .fold(f32::MAX, f32::min);
        off <= PLAN_ERROR_M && (points[k][1] - grade).abs() <= HEIGHT_ERROR_M
    });
    (curve, close && length <= MAX_LENGTH_M)
}

fn segment_distance(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let t = ((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-6);
    let t = t.clamp(0.0, 1.0);
    distance(p, [a[0] + d[0] * t, a[1] + d[1] * t])
}

/// Adds every highway of `map_roads` that lies within `half` of the centre.
pub(crate) fn spawn(roads: &mut Roads, map_roads: &[MapRoad], half: [f32; 2]) {
    let mut profile_id = None;
    // Roads that meet share their node; map points match to the metre.
    let mut nodes: HashMap<[i32; 2], u32> = HashMap::new();
    for road in map_roads.iter().filter(|road| road.is_highway()) {
        for points in road.points.split(|&p| !inside(half, p)) {
            if points.len() < 2 {
                continue;
            }
            let id = *profile_id.get_or_insert_with(|| {
                let highway = profile(&roads.profiles[0]);
                roads.add_profile(highway).expect("valid highway profile")
            });
            let mut node = |roads: &mut Roads, p: [f32; 3]| {
                *nodes
                    .entry([p[0].round() as i32, p[2].round() as i32])
                    .or_insert_with(|| roads.add_node(plan(p)))
            };
            let mut i = 0;
            while i + 1 < points.len() {
                let mut j = i + 1;
                while j + 1 < points.len() && fit(points, i, j + 1).1 {
                    j += 1;
                }
                let curve = fit(points, i, j).0;
                let a = node(roads, points[i]);
                let b = node(roads, points[j]);
                let heights = ElevationMode::Fixed {
                    a: points[i][1],
                    b: points[j][1],
                };
                // Two records over the same ground are one road.
                let _ = roads.add_curved_segment_with_elevation(
                    a, b, id, curve[1], curve[2], heights,
                );
                i = j;
            }
            roads.map_highways = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mapdata::RoadClass;

    fn road(name: &str, class: RoadClass, from: f32, to: f32) -> MapRoad {
        MapRoad {
            name: name.into(),
            class,
            is_bridge: false,
            width: 11.0,
            points: (0..=40)
                .map(|i| {
                    let x = from + (to - from) * i as f32 / 40.0;
                    [x, 5.0 + x * 0.01, (x / 150.0).sin() * 20.0]
                })
                .collect(),
        }
    }

    #[test]
    fn only_highways_spawn_joined_and_inside_the_bounds() {
        let mut roads = Roads::default();
        let map = [
            road("State Highway 112", RoadClass::Secondary, 0.0, 480.0),
            road("State Highway 112", RoadClass::Secondary, 480.0, 960.0),
            road("Cape Loop Road", RoadClass::Secondary, -900.0, -400.0),
            road("", RoadClass::Residential, -300.0, -100.0),
        ];
        spawn(&mut roads, &map, [800.0, 800.0]);
        assert!(roads.map_highways);
        assert!(roads.segments.len() >= 8);
        assert_eq!(roads.nodes.len(), roads.segments.len() + 1, "one chain");
        assert!(roads.nodes.iter().all(|n| (0.0..780.0).contains(&n.pos[0])));
        let highway = roads.get_profile(roads.segments[0].profile_id).unwrap();
        assert_eq!(highway.sidewalk_width, 0.0);
    }
}

#[cfg(test)]
mod map_tests;

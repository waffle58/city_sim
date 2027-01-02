//! Which map roads are highways, and the widths they get. Runs once when a map
//! is read, so the ground's road beds, the scenery beyond the city's edge and
//! the city's own roads all share one line and one width.

use std::collections::HashSet;

use crate::mapdata::{MapRoad, RoadClass};

pub const TWO_LANE_WIDTH_M: f32 = 8.7;
/// Four 3.65 m lanes, 2.44 m outside shoulders and an 11.4 m median.
pub const DIVIDED_WIDTH_M: f32 = 30.9;

/// Ends of designated roads this close to another one join it.
const SNAP_M: f32 = 8.0;

enum Kind {
    TwoLane,
    Divided,
    /// Two lanes that become divided at this point, towards +x.
    DividedFrom([f32; 2]),
}

/// Map name, class and cross-section of every highway of the shipped map.
const TABLE: [(&str, RoadClass, Kind); 8] = [
    (
        "State Highway 112",
        RoadClass::Secondary,
        Kind::DividedFrom([17463.0, -5713.0]),
    ),
    ("Bayview Avenue", RoadClass::Secondary, Kind::TwoLane),
    ("Fort Street", RoadClass::Secondary, Kind::TwoLane),
    ("3rd Avenue", RoadClass::Secondary, Kind::TwoLane),
    ("Makah Passage", RoadClass::Unclassified, Kind::TwoLane),
    ("Makah Passage Road", RoadClass::Unclassified, Kind::TwoLane),
    ("Sekiu River Road", RoadClass::Unclassified, Kind::TwoLane),
    ("Hoko Ozette Road", RoadClass::Tertiary, Kind::Divided),
];

fn kind(road: &MapRoad) -> Option<&'static Kind> {
    TABLE
        .iter()
        .find(|(name, class, _)| *name == road.name && *class == road.class)
        .map(|(_, _, kind)| kind)
}

/// Whether the table names this road, or it is a trunk or numbered state road.
pub fn is_highway(road: &MapRoad) -> bool {
    road.class == RoadClass::Trunk
        || ["State Highway ", "State Route "]
            .iter()
            .any(|prefix| road.name.starts_with(prefix))
        || kind(road).is_some()
}

pub fn is_divided(road: &MapRoad) -> bool {
    road.width >= DIVIDED_WIDTH_M - 0.1
}

pub(super) fn key(p: [f32; 3]) -> [i32; 2] {
    [p[0].round() as i32, p[2].round() as i32]
}

/// Joins loose ends, splits the partly divided road and sets the widths.
pub(crate) fn apply(roads: &mut Vec<MapRoad>) {
    let listed: Vec<usize> = (0..roads.len())
        .filter(|&i| kind(&roads[i]).is_some() && roads[i].points.len() > 1)
        .collect();
    join_ends(roads, &listed);
    for i in listed {
        let width = match kind(&roads[i]) {
            Some(Kind::Divided) => DIVIDED_WIDTH_M,
            Some(&Kind::DividedFrom(from)) => widen_from(roads, i, from),
            _ => TWO_LANE_WIDTH_M,
        };
        roads[i].width = width;
    }
}

/// Width of road `i`, which is cut in two where the divided part begins on it.
fn widen_from(roads: &mut Vec<MapRoad>, i: usize, from: [f32; 2]) -> f32 {
    let points = &mut roads[i].points;
    if points[0][0] > points[points.len() - 1][0] {
        points.reverse();
    }
    let near = |p: &[f32; 3]| (p[0] - from[0]).hypot(p[2] - from[1]);
    let cut = (0..points.len())
        .min_by(|&a, &b| near(&points[a]).total_cmp(&near(&points[b])))
        .filter(|&k| near(&points[k]) < SNAP_M && k > 0 && k + 1 < points.len());
    let Some(cut) = cut else {
        return if points[0][0] >= from[0] - SNAP_M {
            DIVIDED_WIDTH_M
        } else {
            TWO_LANE_WIDTH_M
        };
    };
    let east = points.split_off(cut);
    points.push(east[0]);
    let divided = MapRoad {
        width: DIVIDED_WIDTH_M,
        points: east,
        ..roads[i].clone()
    };
    roads.push(divided);
    TWO_LANE_WIDTH_M
}

/// Moves the end of a listed road that stops just short of another listed road
/// onto it, and gives that road a point there.
fn join_ends(roads: &mut [MapRoad], listed: &[usize]) {
    for &i in listed {
        for last in [false, true] {
            let index = if last { roads[i].points.len() - 1 } else { 0 };
            let end = roads[i].points[index];
            let others = || listed.iter().copied().filter(|&j| j != i);
            if others().any(|j| roads[j].points.iter().any(|&p| key(p) == key(end))) {
                continue;
            }
            let best = others()
                .flat_map(|j| (1..roads[j].points.len()).map(move |k| (j, k)))
                .map(|(j, k)| {
                    let (a, b) = (roads[j].points[k - 1], roads[j].points[k]);
                    let d = [b[0] - a[0], b[2] - a[2]];
                    let t = ((end[0] - a[0]) * d[0] + (end[2] - a[2]) * d[1])
                        / (d[0] * d[0] + d[1] * d[1]).max(1e-6);
                    let t = t.clamp(0.0, 1.0);
                    let at: [f32; 3] = std::array::from_fn(|n| a[n] + (b[n] - a[n]) * t);
                    ((at[0] - end[0]).hypot(at[2] - end[2]), j, k, at)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((off, j, k, mut at)) = best else {
                continue;
            };
            if off > SNAP_M {
                continue;
            }
            let (a, b) = (roads[j].points[k - 1], roads[j].points[k]);
            let apart = |p: [f32; 3]| (p[0] - at[0]).hypot(p[2] - at[2]);
            if apart(a) < 2.0 || apart(b) < 2.0 {
                at = if apart(a) < apart(b) { a } else { b };
            } else {
                roads[j].points.insert(k, at);
            }
            roads[i].points[index] = at;
        }
    }
}

/// Points where highways end or meet, which must become nodes.
pub(super) fn ends(roads: &[MapRoad]) -> HashSet<[i32; 2]> {
    roads
        .iter()
        .filter(|road| is_highway(road) && !road.points.is_empty())
        .flat_map(|road| [key(road.points[0]), key(road.points[road.points.len() - 1])])
        .collect()
}

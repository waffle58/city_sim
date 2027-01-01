//! Crosswalks, stop lines and lane arrows on the approaches to junctions.
//!
//! Everything is laid out in (distance back from the junction mouth, offset to
//! the approaching driver's right) and mapped through the road's own frame and
//! height, so it follows curves, slopes and bridges like the lane lines do.
//!
//! Sides are as seen in the world (+x east, +z south) under US right-hand
//! traffic: positive lateral is on the right of a driver heading from `a` to
//! `b`, where the profile keeps its A-to-B lanes.

use godot::prelude::*;

use super::surface::{road_cross_section_frame, road_grade_normal};

/// Same height as the lane lines.
const LIFT: f32 = 0.085;
/// Faster roads are highways: traffic there does not stop or cross on foot.
const FREEWAY_SPEED: f32 = 24.0;
const WALK_START: f32 = 0.5;
const WALK_DEPTH: f32 = 2.5;
const BAR_WIDTH: f32 = 0.6;
const STOP_WIDTH: f32 = 0.45;
const ARROW_GAP: f32 = 2.0;
const ARROW_LENGTH: f32 = 3.4;

/// Moves an arrow can show: left, through, right.
type Moves = [bool; 3];

#[derive(Default)]
struct Approach {
    crosswalk: bool,
    stop: Option<f32>,
    /// Lateral offset of each arrowed lane and what it allows.
    arrows: Vec<(f32, Moves)>,
}

/// Markings for one segment: `[end at node a, end at node b]`.
#[derive(Default)]
pub(super) struct SegmentMarks {
    ends: [Approach; 2],
    trims: [f32; 2],
    /// How far the lane lines must stop short of each mouth.
    pub(super) setback: [f32; 2],
}

/// Lane moves, ordered from the driver's left to right.
fn lane_moves(count: usize, available: Moves) -> Vec<Moves> {
    let [left, through, right] = available;
    let mut lanes = vec![[false, through, false]; count];
    if through {
        if left {
            // A dedicated left-turn lane, the usual US layout.
            lanes[0] = [true, false, false];
        }
        if right {
            lanes[count - 1][2] = true;
        }
    } else {
        for (i, lane) in lanes.iter_mut().enumerate() {
            let on_left = !right || (left && i < count.div_ceil(2));
            *lane = [on_left, false, !on_left];
        }
    }
    lanes
}

/// A freeway merge or diverge is not an intersection.
fn is_merge_or_diverge(roads: &sim::Roads, node_id: u32) -> bool {
    let mut arriving = 0;
    let mut leaving = 0;
    for (_, sid) in roads.neighbors(node_id) {
        let Some((seg, profile)) = roads
            .get_segment(sid)
            .and_then(|s| Some((s, roads.get_profile(s.profile_id)?)))
        else {
            return false;
        };
        let into_b = incoming_side(profile, 1).is_some();
        let into_a = incoming_side(profile, 0).is_some();
        if into_a && into_b {
            return false;
        }
        let at_a = seg.a == node_id;
        arriving += usize::from(if at_a { into_a } else { into_b });
        leaving += usize::from(if at_a { into_b } else { into_a });
    }
    arriving <= 1 || leaving <= 1
}

/// Profile side holding the lanes that drive into the junction at `end`
/// (0 is node `a`), if any do.
fn incoming_side(profile: &sim::RoadProfile, end: usize) -> Option<u8> {
    let side = sim::RoadProfile::travel_side(end == 1);
    (profile.lane_count_on(side) > 0).then_some(side)
}

/// The turns a driver arriving along `from` has at this node.
fn available_moves(roads: &sim::Roads, node_id: u32, from: u32) -> Moves {
    // Direction in which a segment leaves the node.
    let away = |sid: u32| {
        let seg = roads.get_segment(sid)?;
        let at_a = seg.a == node_id;
        let (_, t) = roads.centerline_at(sid, if at_a { 0.0 } else { seg.length });
        let sign = if at_a { 1.0 } else { -1.0 };
        Some((seg, at_a, [t[0] * sign, t[1] * sign]))
    };
    let mut moves = [false; 3];
    let Some((_, _, back)) = away(from) else {
        return moves;
    };
    let heading = [-back[0], -back[1]];
    let right = [-heading[1], heading[0]];
    for (_, sid) in roads.neighbors(node_id) {
        let Some((seg, at_a, dir)) = away(sid) else {
            continue;
        };
        // An exit needs lanes that lead away: none on a one-way pointing in.
        let leads_away = roads.get_profile(seg.profile_id).is_some_and(|p| {
            let far_end = usize::from(at_a);
            sid != from && incoming_side(p, far_end).is_some()
        });
        if !leads_away {
            continue;
        }
        let ahead = dir[0] * heading[0] + dir[1] * heading[1];
        let across = dir[0] * right[0] + dir[1] * right[1];
        let turn = if ahead > 0.5 && across.abs() < 0.5 {
            1
        } else if across > 0.0 {
            2
        } else {
            0
        };
        moves[turn] = true;
    }
    moves
}

pub(super) fn plan(roads: &sim::Roads, seg: &sim::RoadSegment, trims: [f32; 2]) -> SegmentMarks {
    let mut marks = SegmentMarks {
        trims,
        ..Default::default()
    };
    let Some(profile) = roads.get_profile(seg.profile_id) else {
        return marks;
    };
    // A profile drawn without any lines stays unmarked.
    if profile.speed_limit >= FREEWAY_SPEED
        || (profile.center_marking_style == "none" && profile.lane_marking_style == "none")
    {
        return marks;
    }
    for (end, node_id) in [seg.a, seg.b].into_iter().enumerate() {
        if trims[end] <= 0.0
            || roads.neighbors(node_id).len() < 3
            || is_merge_or_diverge(roads, node_id)
        {
            continue;
        }
        // Each junction end of a short link may only use half of it.
        let shared = if trims[1 - end] > 0.0 { 0.5 } else { 1.0 };
        let room = (seg.length - trims[0] - trims[1]).max(0.0) * shared;
        let approach = &mut marks.ends[end];
        let mut used = 0.0;

        let has_lanes = profile.lane_count_on(0) + profile.lane_count_on(1) > 0;
        let has_walks = profile.sidewalk_width_on(0) > 0.0 && profile.sidewalk_width_on(1) > 0.0;
        if has_lanes && has_walks && room >= WALK_START + WALK_DEPTH {
            approach.crosswalk = true;
            used = WALK_START + WALK_DEPTH;
        }

        let incoming = incoming_side(profile, end);
        let count = incoming.map_or(0, |side| profile.lane_count_on(side) as usize);
        if count > 0 {
            let stop = used + if approach.crosswalk { 1.2 } else { 0.8 };
            if room >= stop + STOP_WIDTH {
                approach.stop = Some(stop);
                used = stop + STOP_WIDTH;
            }
        }
        marks.setback[end] = used;

        if approach.stop.is_none()
            || count < 2
            || profile.lane_width() < 1.8
            || room < used + ARROW_GAP + ARROW_LENGTH
        {
            continue;
        }
        let available = available_moves(roads, node_id, seg.id);
        // Straight on only needs no arrows.
        let Some(side) = incoming.filter(|_| available[0] || available[2]) else {
            continue;
        };
        let mouth = if end == 0 {
            trims[0]
        } else {
            seg.length - trims[1]
        };
        let (center, tangent) = roads.centerline_at(seg.id, mouth);
        let right_sign = if end == 1 { 1.0 } else { -1.0 };
        let mut laterals: Vec<f32> = (0..count as u8)
            .map(|lane| {
                let p = roads.lane_point_on_side(seg.id, side, lane, mouth);
                (p[0] - center[0]) * -tangent[1] + (p[1] - center[1]) * tangent[0]
            })
            .collect();
        laterals.sort_by(|a, b| (a * right_sign).total_cmp(&(b * right_sign)));
        approach.arrows = laterals
            .into_iter()
            .zip(lane_moves(count, available))
            .collect();
    }
    marks
}

/// Writes marking triangles for one approach.
struct Painter<'a> {
    roads: &'a sim::Roads,
    terrain: &'a sim::Terrain,
    seg: &'a sim::RoadSegment,
    end: usize,
    trim: f32,
    positions: &'a mut Vec<Vector3>,
    normals: &'a mut Vec<Vector3>,
    uvs: &'a mut Vec<Vector2>,
    indices: &'a mut Vec<i32>,
}

impl Painter<'_> {
    fn distance(&self, s: f32) -> f32 {
        if self.end == 0 {
            self.trim + s
        } else {
            self.seg.length - self.trim - s
        }
    }

    fn vertex(&mut self, d: f32, lateral: f32) {
        let (center, tangent, left, miter) = road_cross_section_frame(self.roads, self.seg.id, d);
        let height = |d: f32| self.roads.height_at_distance(self.seg.id, d, self.terrain);
        let (lo, hi) = ((d - 0.25).max(0.0), (d + 0.25).min(self.seg.length));
        let normal = road_grade_normal(tangent, height(lo), height(hi), hi - lo);
        let x = center[0] + left[0] * lateral * miter;
        let z = center[1] + left[1] * lateral * miter;
        self.positions.push(Vector3::new(x, height(d) + LIFT, z));
        self.normals.push(normal);
        self.uvs.push(Vector2::new(x, z));
    }

    /// A triangle of (distance along segment, lateral) points, wound to face up.
    fn triangle(&mut self, mut p: [[f32; 2]; 3]) {
        let cross =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]);
        if cross < 0.0 {
            p.swap(1, 2);
        }
        let base = self.positions.len() as i32;
        for [d, lateral] in p {
            self.vertex(d, lateral);
        }
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    /// A rectangle, cut every half metre so it follows the grade and the curve.
    fn rect(&mut self, s0: f32, s1: f32, lat0: f32, lat1: f32) {
        let (a, b) = (self.distance(s0), self.distance(s1));
        let (d0, d1) = (a.min(b), a.max(b));
        let steps = (((d1 - d0) / 0.5).ceil() as usize).max(1);
        for i in 0..steps {
            let x = d0 + (d1 - d0) * i as f32 / steps as f32;
            let y = d0 + (d1 - d0) * (i + 1) as f32 / steps as f32;
            self.triangle([[x, lat0], [x, lat1], [y, lat0]]);
            self.triangle([[x, lat1], [y, lat1], [y, lat0]]);
        }
    }

    /// An arrow whose tip is `tip` back from the mouth, centred on a lane.
    fn arrow(&mut self, tip: f32, lane: f32, scale: f32, moves: Moves) {
        let right_sign = if self.end == 1 { 1.0 } else { -1.0 };
        // `f` runs toward the junction, `r` to the driver's right.
        let s = |f: f32| tip + ARROW_LENGTH - f;
        let lat = |r: f32| lane + right_sign * r * scale;
        let stem = if moves[1] { 2.4 } else { 1.7 };
        self.rect(s(stem), s(0.0), lat(-0.09), lat(0.09));
        if moves[1] {
            let base = self.distance(s(2.4));
            let point = self.distance(s(ARROW_LENGTH));
            self.triangle([[base, lat(-0.32)], [base, lat(0.32)], [point, lat(0.0)]]);
        }
        for (turns, side) in [(moves[0], -1.0), (moves[2], 1.0)] {
            if !turns {
                continue;
            }
            self.rect(s(1.7), s(1.5), lat(0.09 * side), lat(0.5 * side));
            let near = self.distance(s(1.25));
            let far = self.distance(s(1.95));
            let mid = self.distance(s(1.6));
            self.triangle([
                [near, lat(0.5 * side)],
                [far, lat(0.5 * side)],
                [mid, lat(0.98 * side)],
            ]);
        }
    }
}

pub(super) fn append(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    seg: &sim::RoadSegment,
    marks: &SegmentMarks,
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
) {
    let Some(profile) = roads.get_profile(seg.profile_id) else {
        return;
    };
    for (end, approach) in marks.ends.iter().enumerate() {
        let mut paint = Painter {
            roads,
            terrain,
            seg,
            end,
            trim: marks.trims[end],
            positions: &mut *positions,
            normals: &mut *normals,
            uvs: &mut *uvs,
            indices: &mut *indices,
        };
        if approach.crosswalk {
            // Continental bars, curb to curb, centred on the carriageway.
            let high = profile.cross_section_on(0).curb_inner - 0.2;
            let low = profile.cross_section_on(1).curb_inner + 0.2;
            let bars = ((high - low + BAR_WIDTH) / (2.0 * BAR_WIDTH)).floor() as usize;
            let used = (2.0 * bars as f32 - 1.0) * BAR_WIDTH;
            let first = low + (high - low - used) * 0.5;
            for bar in 0..bars {
                let lat = first + bar as f32 * 2.0 * BAR_WIDTH;
                paint.rect(WALK_START, WALK_START + WALK_DEPTH, lat, lat + BAR_WIDTH);
            }
        }
        if let Some(stop) = approach.stop {
            let Some(side) = incoming_side(profile, end) else {
                continue;
            };
            let section = profile.cross_section_on(side);
            paint.rect(stop, stop + STOP_WIDTH, 0.0, section.carriageway_edge);
        }
        let scale = (profile.lane_width() / 3.0).min(1.0);
        for &(lane, moves) in &approach.arrows {
            paint.arrow(marks.setback[end] + ARROW_GAP, lane, scale, moves);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::build_road_mesh_data;
    use super::*;

    fn crossing(profile: u32, arms: &[[f32; 2]]) -> sim::Roads {
        let mut roads = sim::Roads::default();
        let center = roads.add_node([0.0, 0.0]);
        for &p in arms {
            let end = roads.add_node(p);
            roads.add_segment(end, center, profile).unwrap();
        }
        roads.rebuild_adjacency();
        roads
    }

    const CROSS: [[f32; 2]; 4] = [[-80.0, 0.0], [80.0, 0.0], [0.0, -80.0], [0.0, 80.0]];

    fn planned(roads: &sim::Roads, segment: usize) -> SegmentMarks {
        let seg = &roads.segments[segment];
        let trim = |node| {
            if roads.neighbors(node).len() < 2 {
                0.0
            } else {
                roads.junction_trim_distance(node, seg.id).unwrap_or(0.0)
            }
        };
        plan(roads, seg, [trim(seg.a), trim(seg.b)])
    }

    #[test]
    fn lane_moves_give_every_available_turn_a_lane() {
        let (l, t, r) = (
            [true, false, false],
            [false, true, false],
            [false, false, true],
        );
        assert_eq!(lane_moves(2, [true; 3]), vec![l, [false, true, true]]);
        assert_eq!(lane_moves(3, [true, false, true]), vec![l, l, r]);
        assert_eq!(lane_moves(2, [false, true, false]), vec![t, t]);
    }

    #[test]
    fn junction_approaches_get_crosswalk_stop_line_and_arrows_on_their_lanes() {
        // Avenue: two lanes each way, with sidewalks.
        let roads = crossing(1, &CROSS);
        // Segment 0 runs east into the junction, so its marked end is `b`.
        let marks = planned(&roads, 0);
        let end = &marks.ends[1];
        assert!(end.crosswalk && end.stop.is_some());
        assert_eq!(end.arrows.len(), 2);
        // Eastbound drivers have +z on their right; incoming lanes are there.
        let (_, _, left, _) = road_cross_section_frame(&roads, roads.segments[0].id, 40.0);
        assert!(end.arrows.iter().all(|&(lat, _)| lat * left[1] > 0.0));
        let rightmost = end.arrows.last().unwrap();
        assert!(rightmost.0 * left[1] > end.arrows[0].0 * left[1]);
        assert_eq!(end.arrows[0].1, [true, false, false]);
        assert_eq!(rightmost.1, [false, true, true]);
        assert_eq!(marks.setback[0], 0.0);
    }

    #[test]
    fn turn_arrows_follow_the_world_side_and_one_way_exits() {
        // A driver heading east with a single side road to the south can turn right.
        let tee = crossing(1, &[[-80.0, 0.0], [80.0, 0.0], [0.0, 80.0]]);
        let from = tee.segments[0].id;
        assert_eq!(
            available_moves(&tee, tee.segments[0].b, from),
            [false, true, true]
        );

        // One-way streets crossing: west and north arrive, east and south leave.
        let mut roads = crossing(1, &CROSS);
        let avenue = &mut roads.profiles[1];
        avenue.direction = sim::RoadDirection::OneWayAToB;
        avenue.left_lanes = Some(0);
        avenue.right_lanes = Some(4);
        let mut leaving = avenue.clone();
        leaving.id = 99;
        leaving.direction = sim::RoadDirection::OneWayBToA;
        leaving.left_lanes = Some(4);
        leaving.right_lanes = Some(0);
        roads.profiles.push(leaving);
        roads.segments[1].profile_id = 99;
        roads.segments[3].profile_id = 99;
        assert!(planned(&roads, 0).ends[1].stop.is_some());
        assert!(planned(&roads, 1).ends[1].stop.is_none());
        // From the west: straight on, or right to the south.
        assert_eq!(
            available_moves(&roads, roads.segments[0].b, roads.segments[0].id),
            [false, true, true]
        );
    }

    #[test]
    fn arrows_sit_on_the_lanes_the_simulation_connects() {
        let terrain = sim::Terrain::default_world();
        for (back, ahead) in [(2, 2), (1, 3), (3, 1), (0, 4)] {
            let mut roads = crossing(1, &CROSS);
            let mut approach = roads.profiles[1].clone();
            approach.id = 99;
            approach.left_lanes = Some(back);
            approach.right_lanes = Some(ahead);
            roads.profiles.push(approach);
            roads.segments[0].profile_id = 99;
            let (id, center) = (roads.segments[0].id, roads.segments[0].b);
            // Eastbound into the origin: the lateral offset is world +z.
            let mut lanes: Vec<f32> = roads
                .lane_connections(center, &terrain)
                .iter()
                .filter(|c| c.from_segment == id)
                .map(|c| c.points[0][2])
                .collect();
            lanes.sort_by(f32::total_cmp);
            lanes.dedup();
            assert_eq!(lanes.len(), ahead as usize);
            let marks = planned(&roads, 0);
            assert!(marks.ends[1].stop.is_some());
            let arrows = &marks.ends[1].arrows;
            assert_eq!(arrows.len(), if ahead > 1 { ahead as usize } else { 0 });
            for (arrow, lane) in arrows.iter().zip(lanes) {
                assert!(lane > 0.0 && (arrow.0 - lane).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn continuations_and_unsidewalked_roads_are_respected() {
        let straight = crossing(1, &[[-80.0, 0.0], [80.0, 20.0]]);
        assert_eq!(planned(&straight, 0).setback, [0.0, 0.0]);

        let mut roads = crossing(0, &CROSS);
        roads.profiles[0].sidewalk_width = 0.0;
        roads.profiles[0].width -= 3.0;
        let end = &planned(&roads, 0).ends[1];
        assert!(!end.crosswalk && end.stop.is_some() && end.arrows.is_empty());

        roads.profiles[0].center_marking_style = "none".into();
        roads.profiles[0].lane_marking_style = "none".into();
        assert!(planned(&roads, 0).ends[1].stop.is_none());
    }

    #[test]
    fn junction_markings_face_up_at_lane_line_height() {
        let roads = crossing(1, &CROSS);
        let terrain = sim::Terrain::default_world();
        let mesh = build_road_mesh_data(&roads, &terrain, None);
        let road_y = mesh
            .asphalt_positions
            .iter()
            .map(|p| p.y)
            .fold(f32::NEG_INFINITY, f32::max);
        for t in mesh.marking_indices.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| mesh.marking_positions[t[i] as usize]);
            assert!((b - a).cross(c - a).y <= 1e-5, "triangle faces down");
            assert!(a.y > road_y + 0.01);
        }
    }
}

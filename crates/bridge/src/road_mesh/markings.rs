//! Painted lines: along segments, through bends and around corners.

use godot::prelude::*;

use super::*;

pub(super) fn marking_chain_coordinate(roads: &sim::Roads, seg_id: u32) -> (f32, f32) {
    let Some(target) = roads.get_segment(seg_id) else {
        return (0.0, 1.0);
    };
    let profile_id = target.profile_id;
    let compatible = |id: u32| {
        roads
            .get_segment(id)
            .is_some_and(|s| s.profile_id == profile_id)
    };
    let trace_end = |mut node: u32, mut previous: u32| {
        let mut seen = HashSet::new();
        for _ in 0..=roads.segments.len() {
            let neighbors = roads.neighbors(node);
            if neighbors.len() != 2 || !neighbors.iter().all(|(_, id)| compatible(*id)) {
                break;
            }
            let Some((next_node, next_seg)) = neighbors.into_iter().find(|(_, id)| *id != previous)
            else {
                break;
            };
            if !seen.insert(next_seg) {
                break;
            }
            node = next_node;
            previous = next_seg;
        }
        node
    };
    let end_a = trace_end(target.a, seg_id);
    let end_b = trace_end(target.b, seg_id);
    let degree = |node: u32| roads.neighbors(node).len();
    let rank = |node: u32| (if degree(node) == 1 { 0u8 } else { 1u8 }, node);
    let start_node = if rank(end_a) <= rank(end_b) {
        end_a
    } else {
        end_b
    };
    // A branch has no unique through-chain direction. Anchor its connected
    // marking run at the selected target endpoint rather than crossing a branch.
    if degree(start_node) > 2 {
        return if start_node == target.a {
            (0.0, 1.0)
        } else {
            (target.length, -1.0)
        };
    }
    let mut node = start_node;
    let mut previous = None;
    let mut distance = 0.0f32;
    let mut seen = HashSet::new();
    for _ in 0..=roads.segments.len() {
        let neighbors = roads.neighbors(node);
        let next = if let Some(prev) = previous {
            if neighbors.len() != 2 || !neighbors.iter().all(|(_, id)| compatible(*id)) {
                None
            } else {
                neighbors.into_iter().find(|(_, id)| *id != prev)
            }
        } else {
            neighbors.into_iter().find(|(_, id)| compatible(*id))
        };
        let Some((next_node, next_seg)) = next else {
            break;
        };
        if !seen.insert(next_seg) {
            break;
        }
        if let Some(previous_seg) = previous {
            distance += bend_chain_adjustment(roads, node, previous_seg, next_seg);
        }
        if next_seg == seg_id {
            return if node == target.a {
                (distance, 1.0)
            } else {
                (distance + target.length, -1.0)
            };
        }
        let Some(segment) = roads.get_segment(next_seg) else {
            break;
        };
        distance += segment.length;
        previous = Some(next_seg);
        node = next_node;
    }
    if start_node == target.a {
        (0.0, 1.0)
    } else {
        (target.length, -1.0)
    }
}

#[derive(Clone, Copy)]
pub(super) struct CubicMarkingPath {
    pub(super) p0: [f32; 2],
    pub(super) p1: [f32; 2],
    pub(super) p2: [f32; 2],
    pub(super) p3: [f32; 2],
}

pub(super) struct BendMarkingGeometry {
    pub(super) start_segment: u32,
    pub(super) end_segment: u32,
    pub(super) start_distance: f32,
    pub(super) end_distance: f32,
    pub(super) start_trim: f32,
    pub(super) end_trim: f32,
    pub(super) start_offset_sign: f32,
    pub(super) end_offset_sign: f32,
    pub(super) center_path: CubicMarkingPath,
    pub(super) arc_table: Vec<(f32, f32)>,
    pub(super) length: f32,
}

pub(super) struct BendMarkingSpec {
    pub(super) offset: f32,
    pub(super) half_width: f32,
    pub(super) family: u8,
    pub(super) style: String,
    pub(super) color: String,
}

pub(super) fn cubic_marking_point(path: CubicMarkingPath, t: f32) -> [f32; 2] {
    let mt = 1.0 - t;
    [
        path.p0[0] * mt.powi(3)
            + 3.0 * path.p1[0] * mt.powi(2) * t
            + 3.0 * path.p2[0] * mt * t.powi(2)
            + path.p3[0] * t.powi(3),
        path.p0[1] * mt.powi(3)
            + 3.0 * path.p1[1] * mt.powi(2) * t
            + 3.0 * path.p2[1] * mt * t.powi(2)
            + path.p3[1] * t.powi(3),
    ]
}

pub(super) fn cubic_marking_tangent(path: CubicMarkingPath, t: f32) -> [f32; 2] {
    let mt = 1.0 - t;
    let dx = 3.0 * mt.powi(2) * (path.p1[0] - path.p0[0])
        + 6.0 * mt * t * (path.p2[0] - path.p1[0])
        + 3.0 * t.powi(2) * (path.p3[0] - path.p2[0]);
    let dy = 3.0 * mt.powi(2) * (path.p1[1] - path.p0[1])
        + 6.0 * mt * t * (path.p2[1] - path.p1[1])
        + 3.0 * t.powi(2) * (path.p3[1] - path.p2[1]);
    let length = (dx * dx + dy * dy).sqrt().max(1e-6);
    [dx / length, dy / length]
}

pub(super) fn cubic_marking_path(
    start: [f32; 2],
    end: [f32; 2],
    start_tangent: [f32; 2],
    end_tangent: [f32; 2],
    handle: f32,
) -> CubicMarkingPath {
    CubicMarkingPath {
        p0: start,
        p1: [
            start[0] + start_tangent[0] * handle,
            start[1] + start_tangent[1] * handle,
        ],
        p2: [
            end[0] - end_tangent[0] * handle,
            end[1] - end_tangent[1] * handle,
        ],
        p3: end,
    }
}

pub(super) fn cubic_marking_arc_table(path: CubicMarkingPath) -> Vec<(f32, f32)> {
    let mut table = Vec::with_capacity(65);
    let mut previous = cubic_marking_point(path, 0.0);
    let mut distance = 0.0;
    table.push((0.0, distance));
    for step in 1..=64 {
        let t = step as f32 / 64.0;
        let point = cubic_marking_point(path, t);
        distance += ((point[0] - previous[0]).powi(2) + (point[1] - previous[1]).powi(2)).sqrt();
        table.push((t, distance));
        previous = point;
    }
    table
}

pub(super) fn cubic_marking_t_at_distance(table: &[(f32, f32)], distance: f32) -> f32 {
    let Some((_, pair)) = table
        .windows(2)
        .enumerate()
        .find(|(_, pair)| pair[1].1 >= distance)
    else {
        return 1.0;
    };
    let span = pair[1].1 - pair[0].1;
    let ratio = if span > 1e-6 {
        (distance - pair[0].1) / span
    } else {
        0.0
    };
    pair[0].0 + (pair[1].0 - pair[0].0) * ratio.clamp(0.0, 1.0)
}

pub(super) fn bend_marking_geometry(
    roads: &sim::Roads,
    node_id: u32,
    start_segment: u32,
    end_segment: u32,
) -> Option<BendMarkingGeometry> {
    if !roads.is_two_arm_bend(node_id) {
        return None;
    }
    let start = roads.get_segment(start_segment)?;
    let end = roads.get_segment(end_segment)?;
    let start_trim = roads.junction_trim_distance(node_id, start_segment)?;
    let end_trim = roads.junction_trim_distance(node_id, end_segment)?;
    let start_distance = if start.a == node_id {
        start_trim
    } else {
        start.length - start_trim
    };
    let end_distance = if end.a == node_id {
        end_trim
    } else {
        end.length - end_trim
    };
    let (_, start_segment_tangent) = roads.centerline_at(start_segment, start_distance);
    let (_, end_segment_tangent) = roads.centerline_at(end_segment, end_distance);
    let start_tangent = if start.a == node_id {
        [-start_segment_tangent[0], -start_segment_tangent[1]]
    } else {
        start_segment_tangent
    };
    let end_tangent = if end.a == node_id {
        end_segment_tangent
    } else {
        [-end_segment_tangent[0], -end_segment_tangent[1]]
    };
    let (start_center, _, _, _) = roads.cross_section_frame(start_segment, start_distance);
    let (end_center, _, _, _) = roads.cross_section_frame(end_segment, end_distance);
    let chord = ((end_center[0] - start_center[0]).powi(2)
        + (end_center[1] - start_center[1]).powi(2))
    .sqrt();
    let turn = (start_tangent[0] * end_tangent[0] + start_tangent[1] * end_tangent[1])
        .clamp(-1.0, 1.0)
        .acos();
    let cos_quarter_turn = (turn * 0.25).cos();
    let handle = (chord / (3.0 * cos_quarter_turn * cos_quarter_turn)).clamp(0.25, 8.0);
    let center_path =
        cubic_marking_path(start_center, end_center, start_tangent, end_tangent, handle);
    let arc_table = cubic_marking_arc_table(center_path);
    let length = arc_table.last()?.1;
    (length.is_finite() && length > 1e-3).then_some(BendMarkingGeometry {
        start_segment,
        end_segment,
        start_distance,
        end_distance,
        start_trim,
        end_trim,
        start_offset_sign: if start.a == node_id { -1.0 } else { 1.0 },
        end_offset_sign: if end.a == node_id { 1.0 } else { -1.0 },
        center_path,
        arc_table,
        length,
    })
}

pub(super) fn bend_chain_adjustment(roads: &sim::Roads, node_id: u32, a: u32, b: u32) -> f32 {
    let (Some(segment_a), Some(segment_b)) = (roads.get_segment(a), roads.get_segment(b)) else {
        return 0.0;
    };
    if segment_a.profile_id != segment_b.profile_id {
        return 0.0;
    }
    bend_marking_geometry(roads, node_id, a, b).map_or(0.0, |geometry| {
        geometry.length - geometry.start_trim - geometry.end_trim
    })
}

pub(super) fn push_bend_marking_spec(
    specs: &mut Vec<BendMarkingSpec>,
    offset: f32,
    half_width: f32,
    family: u8,
    style: &str,
    color: &str,
) {
    for lateral in marking_laterals(style, offset, 0.22) {
        specs.push(BendMarkingSpec {
            offset: lateral,
            half_width,
            family,
            style: if style == "dashed" { "dashed" } else { "solid" }.to_owned(),
            color: color.to_owned(),
        });
    }
}

pub(super) fn bend_marking_specs(profile: &sim::RoadProfile) -> Vec<BendMarkingSpec> {
    let left = profile.cross_section_on(0);
    let right = profile.cross_section_on(1);
    let left_lanes = profile.lane_count_on(0);
    let right_lanes = profile.lane_count_on(1);
    let left_carriageway = left.carriageway_edge;
    let right_carriageway = -right.carriageway_edge;
    let mut specs = Vec::new();
    if left_carriageway > 0.1 {
        push_bend_marking_spec(
            &mut specs,
            left_carriageway - 0.16,
            0.075,
            0,
            "solid",
            profile.edge_marking_color.as_str(),
        );
    }
    if right_carriageway > 0.1 {
        push_bend_marking_spec(
            &mut specs,
            -(right_carriageway - 0.16),
            0.075,
            0,
            "solid",
            profile.edge_marking_color.as_str(),
        );
    }
    if left_lanes > 0 && right_lanes > 0 {
        push_bend_marking_spec(
            &mut specs,
            0.0,
            0.06,
            1,
            profile.center_marking_style.as_str(),
            profile.center_marking_color.as_str(),
        );
    }
    for (side, count) in [(0u8, left_lanes), (1u8, right_lanes)] {
        for boundary in 1..count {
            let offset = if side == 0 {
                boundary as f32 * profile.lane_width()
            } else {
                -(boundary as f32) * profile.lane_width()
            };
            push_bend_marking_spec(
                &mut specs,
                offset,
                0.055,
                2,
                profile.lane_marking_style.as_str(),
                profile.lane_marking_color.as_str(),
            );
        }
    }
    specs
}

pub(super) fn bend_marking_position(
    roads: &sim::Roads,
    geometry: &BendMarkingGeometry,
    at_start: bool,
    offset: f32,
) -> [f32; 2] {
    let (segment, distance) = if at_start {
        (geometry.start_segment, geometry.start_distance)
    } else {
        (geometry.end_segment, geometry.end_distance)
    };
    let (center, _, left, miter) = roads.cross_section_frame(segment, distance);
    [
        center[0] + left[0] * offset * miter,
        center[1] + left[1] * offset * miter,
    ]
}

pub(super) fn append_bend_curve_marking(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    geometry: &BendMarkingGeometry,
    spec: &BendMarkingSpec,
    start_offset: f32,
    end_offset: f32,
    global_start: f32,
    direction: f32,
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
) {
    let intervals = if spec.style == "dashed" {
        dash_intervals_with_endpoint_policy(
            0.0,
            geometry.length,
            3.0,
            6.0,
            global_start,
            direction,
            true,
            true,
        )
    } else {
        vec![(0.0, geometry.length)]
    };
    let start_height =
        roads.height_at_distance(geometry.start_segment, geometry.start_distance, terrain);
    let end_height = roads.height_at_distance(geometry.end_segment, geometry.end_distance, terrain);
    for (distance_start, distance_end) in intervals {
        let steps = (((distance_end - distance_start) / 0.25).ceil() as usize).max(1);
        let base = positions.len() as i32;
        for step in 0..=steps {
            let distance =
                distance_start + (distance_end - distance_start) * step as f32 / steps as f32;
            let t = cubic_marking_t_at_distance(&geometry.arc_table, distance);
            let center = cubic_marking_point(geometry.center_path, t);
            let tangent = cubic_marking_tangent(geometry.center_path, t);
            let left = [-tangent[1], tangent[0]];
            let height = start_height + (end_height - start_height) * t + 0.085;
            for side in [spec.half_width, -spec.half_width] {
                let lateral = start_offset + (end_offset - start_offset) * t + side;
                let x = center[0] + left[0] * lateral;
                let z = center[1] + left[1] * lateral;
                positions.push(Vector3::new(x, height, z));
                normals.push(Vector3::new(0.0, 1.0, 0.0));
                uvs.push(Vector2::new(x, z));
            }
        }
        for step in 0..steps {
            let a = base + step as i32 * 2;
            indices.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    }
}

pub(super) fn corner_edge_marking_rows(
    corner: &sim::JunctionCorner,
    forward: bool,
    outline: &[[f32; 2]],
) -> Option<Vec<[f32; 5]>> {
    if corner.road.len() < 2 || corner.curb_inner.len() < 2 {
        return None;
    }
    let road_points: Vec<_> = if forward {
        corner.road.iter().collect()
    } else {
        corner.road.iter().rev().collect()
    };
    let polygon_center = if outline.len() >= 3 {
        let count = outline.len() as f32;
        Some([
            outline.iter().map(|point| point[0]).sum::<f32>() / count,
            outline.iter().map(|point| point[1]).sum::<f32>() / count,
        ])
    } else {
        None
    };
    let mut rows = Vec::with_capacity(road_points.len());
    for (index, road) in road_points.iter().enumerate() {
        let before = road_points[index.saturating_sub(1)];
        let after = road_points[(index + 1).min(road_points.len() - 1)];
        let tangent = [after[0] - before[0], after[2] - before[2]];
        let tangent_length = (tangent[0] * tangent[0] + tangent[1] * tangent[1]).sqrt();
        if tangent_length < 1e-5 {
            return None;
        }
        let mut inward = [-tangent[1] / tangent_length, tangent[0] / tangent_length];
        if let Some(center) = polygon_center {
            if inward[0] * (center[0] - road[0]) + inward[1] * (center[1] - road[2]) < 0.0 {
                inward = [-inward[0], -inward[1]];
            }
        }
        rows.push([
            road[0] + inward[0] * 0.16,
            road[2] + inward[1] * 0.16,
            inward[0],
            inward[1],
            road[1] + 0.085,
        ]);
    }
    Some(rows)
}

pub(super) fn append_corner_edge_marking(
    rows: &[[f32; 5]],
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
) {
    let count = rows.len();
    if count < 2 {
        return;
    }
    let base = positions.len() as i32;
    for row in rows {
        for side in [0.075, -0.075] {
            let x = row[0] + row[2] * side;
            let z = row[1] + row[3] * side;
            positions.push(Vector3::new(x, row[4], z));
            normals.push(Vector3::new(0.0, 1.0, 0.0));
            uvs.push(Vector2::new(x, z));
        }
    }
    for step in 0..count - 1 {
        let a = base + step as i32 * 2;
        let winding = (positions[(a + 1) as usize] - positions[a as usize])
            .cross(positions[(a + 2) as usize] - positions[a as usize])
            .y;
        if winding > 0.0 {
            indices.extend_from_slice(&[a, a + 2, a + 1, a + 1, a + 2, a + 3]);
        } else {
            indices.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    }
}

pub(super) fn append_bend_markings(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    node_id: u32,
    junction_corners: &[sim::JunctionCorner],
    white_positions: &mut Vec<Vector3>,
    white_normals: &mut Vec<Vector3>,
    white_uvs: &mut Vec<Vector2>,
    white_indices: &mut Vec<i32>,
    yellow_positions: &mut Vec<Vector3>,
    yellow_normals: &mut Vec<Vector3>,
    yellow_uvs: &mut Vec<Vector2>,
    yellow_indices: &mut Vec<i32>,
) {
    let neighbors = roads.neighbors(node_id);
    if neighbors.len() != 2 {
        return;
    }
    let start_segment = neighbors[0].1;
    let end_segment = neighbors[1].1;
    let Some(geometry) = bend_marking_geometry(roads, node_id, start_segment, end_segment) else {
        return;
    };
    let (Some(start_profile_id), Some(end_profile_id)) = (
        roads
            .get_segment(start_segment)
            .map(|segment| segment.profile_id),
        roads
            .get_segment(end_segment)
            .map(|segment| segment.profile_id),
    ) else {
        return;
    };
    let (Some(start_profile), Some(end_profile)) = (
        roads.get_profile(start_profile_id),
        roads.get_profile(end_profile_id),
    ) else {
        return;
    };
    let start_specs = bend_marking_specs(start_profile);
    let end_specs = bend_marking_specs(end_profile);
    let mut used_end_specs = vec![false; end_specs.len()];
    let mut edge_connectors_added = false;
    let outline = roads
        .junction_outline(node_id)
        .map(|(points, _)| points)
        .unwrap_or_default();
    let (start_base, start_direction) = marking_chain_coordinate(roads, start_segment);
    let (end_base, end_direction) = marking_chain_coordinate(roads, end_segment);
    let global_start = start_base + start_direction * geometry.start_distance;
    let global_end = end_base + end_direction * geometry.end_distance;
    let phase_direction = if global_end >= global_start {
        1.0
    } else {
        -1.0
    };

    for start_spec in &start_specs {
        if start_spec.family == 0 && !edge_connectors_added {
            let matching_corners: Vec<_> = junction_corners
                .iter()
                .filter(|corner| {
                    corner.node_id == node_id
                        && ((corner.road_start_segment == start_segment
                            && corner.road_end_segment == end_segment)
                            || (corner.road_start_segment == end_segment
                                && corner.road_end_segment == start_segment))
                })
                .collect();
            let edge_paths: Option<Vec<_>> = matching_corners
                .iter()
                .map(|corner| {
                    let forward = corner.road_start_segment == start_segment;
                    corner_edge_marking_rows(corner, forward, &outline)
                })
                .collect();
            if let Some(edge_paths) = edge_paths.filter(|paths| !paths.is_empty()) {
                for rows in edge_paths {
                    if start_spec.color == "yellow" {
                        append_corner_edge_marking(
                            &rows,
                            yellow_positions,
                            yellow_normals,
                            yellow_uvs,
                            yellow_indices,
                        );
                    } else {
                        append_corner_edge_marking(
                            &rows,
                            white_positions,
                            white_normals,
                            white_uvs,
                            white_indices,
                        );
                    }
                }
                edge_connectors_added = true;
            }
        }
        if start_spec.family == 0 && edge_connectors_added {
            continue;
        }
        let start_pos = bend_marking_position(roads, &geometry, true, start_spec.offset);
        let best_end = end_specs
            .iter()
            .enumerate()
            .filter(|(index, candidate)| {
                !used_end_specs[*index]
                    && candidate.family == start_spec.family
                    && candidate.style == start_spec.style
                    && candidate.color == start_spec.color
            })
            .min_by(|(_, a), (_, b)| {
                let pa = bend_marking_position(roads, &geometry, false, a.offset);
                let pb = bend_marking_position(roads, &geometry, false, b.offset);
                let da = (start_pos[0] - pa[0]).powi(2) + (start_pos[1] - pa[1]).powi(2);
                let db = (start_pos[0] - pb[0]).powi(2) + (start_pos[1] - pb[1]).powi(2);
                da.total_cmp(&db)
            });
        let Some((end_index, end_spec)) = best_end else {
            continue;
        };
        used_end_specs[end_index] = true;
        let start_offset = start_spec.offset * geometry.start_offset_sign;
        let end_offset = end_spec.offset * geometry.end_offset_sign;
        if start_spec.color == "yellow" {
            append_bend_curve_marking(
                roads,
                terrain,
                &geometry,
                start_spec,
                start_offset,
                end_offset,
                global_start,
                phase_direction,
                yellow_positions,
                yellow_normals,
                yellow_uvs,
                yellow_indices,
            );
        } else {
            append_bend_curve_marking(
                roads,
                terrain,
                &geometry,
                start_spec,
                start_offset,
                end_offset,
                global_start,
                phase_direction,
                white_positions,
                white_normals,
                white_uvs,
                white_indices,
            );
        }
    }
}

#[cfg(test)]
pub(super) fn dash_intervals_for_segment(
    start: f32,
    end: f32,
    dash: f32,
    period: f32,
    base: f32,
    direction: f32,
) -> Vec<(f32, f32)> {
    let a = base + direction * start;
    let b = base + direction * end;
    let mut intervals = full_dash_intervals(a.min(b), a.max(b), dash, period);
    for interval in &mut intervals {
        *interval = if direction >= 0.0 {
            (interval.0 - base, interval.1 - base)
        } else {
            (base - interval.1, base - interval.0)
        };
    }
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    intervals
}

pub(super) fn dash_intervals_with_endpoint_policy(
    start: f32,
    end: f32,
    dash: f32,
    period: f32,
    base: f32,
    direction: f32,
    allow_start_clip: bool,
    allow_end_clip: bool,
) -> Vec<(f32, f32)> {
    if !start.is_finite()
        || !end.is_finite()
        || !dash.is_finite()
        || !period.is_finite()
        || !base.is_finite()
        || !direction.is_finite()
        || end <= start
        || dash <= 0.0
        || period <= 0.0
    {
        return Vec::new();
    }
    let global_start = base + direction * start;
    let global_end = base + direction * end;
    let low = global_start.min(global_end);
    let high = global_start.max(global_end);
    let mut dash_start = (low / period).floor() * period;
    let mut intervals = Vec::new();
    while dash_start < high {
        let dash_end = dash_start + dash;
        let clipped_start = dash_start.max(low);
        let clipped_end = dash_end.min(high);
        if clipped_end > clipped_start {
            let (mut local_start, mut local_end) = if direction >= 0.0 {
                (clipped_start - base, clipped_end - base)
            } else {
                (base - clipped_end, base - clipped_start)
            };
            let (raw_start, raw_end) = if direction >= 0.0 {
                (dash_start - base, dash_end - base)
            } else {
                (base - dash_end, base - dash_start)
            };
            if (allow_start_clip || raw_start >= start - 1e-5)
                && (allow_end_clip || raw_end <= end + 1e-5)
            {
                local_start = local_start.max(start);
                local_end = local_end.min(end);
                if local_end > local_start {
                    intervals.push((local_start, local_end));
                }
            }
        }
        dash_start += period;
    }
    intervals.sort_by(|a, b| a.0.total_cmp(&b.0));
    intervals
}

pub(super) fn marking_laterals(style: &str, offset: f32, double_spacing: f32) -> Vec<f32> {
    match style {
        "solid" | "dashed" => vec![offset],
        "double" => vec![offset - double_spacing * 0.5, offset + double_spacing * 0.5],
        _ => Vec::new(),
    }
}

#[cfg(test)]
pub(super) fn full_dash_intervals(
    start: f32,
    end: f32,
    dash_length: f32,
    period: f32,
) -> Vec<(f32, f32)> {
    if !start.is_finite()
        || !end.is_finite()
        || !dash_length.is_finite()
        || !period.is_finite()
        || end <= start
        || dash_length <= 0.0
        || period <= 0.0
    {
        return Vec::new();
    }
    let mut intervals = Vec::new();
    let mut dash = (start / period).ceil() * period;
    while dash + dash_length <= end {
        if dash >= start {
            intervals.push((dash, dash + dash_length));
        }
        dash += period;
    }
    intervals
}

pub(super) fn append_marking_pattern(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    seg_id: u32,
    start: f32,
    end: f32,
    offset: f32,
    half_width: f32,
    style: &str,
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
) {
    if style == "none" || end <= start {
        return;
    }
    let mut append = |d0: f32, d1: f32, lateral: f32| {
        if d1 <= d0 {
            return;
        }
        let steps = (((d1 - d0) / 0.5).ceil() as usize).max(1);
        let base = positions.len() as i32;
        for i in 0..=steps {
            let d = d0 + (d1 - d0) * i as f32 / steps as f32;
            let (center, tangent, left, miter_scale) = road_cross_section_frame(roads, seg_id, d);
            let ground_height = roads.height_at_distance(seg_id, d, terrain);
            let height = ground_height + 0.085;
            let sample_start = (d - 0.25).max(0.0);
            let sample_end = (d + 0.25).min(end);
            let before_h = roads.height_at_distance(seg_id, sample_start, terrain);
            let after_h = roads.height_at_distance(seg_id, sample_end, terrain);
            let normal = road_grade_normal(tangent, before_h, after_h, sample_end - sample_start);
            for side in [lateral + half_width, lateral - half_width] {
                let x = center[0] + left[0] * side * miter_scale;
                let z = center[1] + left[1] * side * miter_scale;
                positions.push(Vector3::new(x, height, z));
                normals.push(normal);
                uvs.push(Vector2::new(x, z));
            }
        }
        for i in 0..steps {
            let a = base + i as i32 * 2;
            indices.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    };
    match style {
        "solid" | "double" => {
            for lateral in marking_laterals(style, offset, 0.22) {
                append(start, end, lateral);
            }
        }
        "dashed" => {
            let (base, direction) = marking_chain_coordinate(roads, seg_id);
            let segment_length = roads
                .get_segment(seg_id)
                .map_or(end, |segment| segment.length);
            let start_is_bend_mouth = roads
                .get_segment(seg_id)
                .is_some_and(|segment| start > 1e-5 && roads.is_two_arm_bend(segment.a));
            let end_is_bend_mouth = roads.get_segment(seg_id).is_some_and(|segment| {
                end < segment.length - 1e-5 && roads.is_two_arm_bend(segment.b)
            });
            for (dash_start, dash_end) in dash_intervals_with_endpoint_policy(
                start,
                end,
                3.0,
                6.0,
                base,
                direction,
                start <= 1e-5 || start_is_bend_mouth,
                end >= segment_length - 1e-5 || end_is_bend_mouth,
            ) {
                append(dash_start, dash_end, offset);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod marking_pattern_tests {
    use super::{
        build_road_mesh_data, dash_intervals_for_segment, dash_intervals_with_endpoint_policy,
        full_dash_intervals, marking_laterals,
    };
    #[test]
    fn clipped_dash_fragments_are_omitted_without_resetting_phase() {
        assert!(full_dash_intervals(0.1, 5.9, 3.0, 6.0).is_empty());
        assert_eq!(
            full_dash_intervals(0.0, 9.0, 3.0, 6.0),
            vec![(0.0, 3.0), (6.0, 9.0)]
        );
        assert_eq!(
            full_dash_intervals(3.1, 15.0, 3.0, 6.0),
            vec![(6.0, 9.0), (12.0, 15.0)]
        );
        assert!(full_dash_intervals(6.01, 8.99, 3.0, 6.0).is_empty());
    }
    #[test]
    fn connected_segment_dash_phase_is_stable_in_both_directions() {
        assert_eq!(
            dash_intervals_for_segment(0.0, 12.0, 3.0, 6.0, 9.0, 1.0),
            vec![(3.0, 6.0), (9.0, 12.0)]
        );
        assert_eq!(
            dash_intervals_for_segment(0.0, 12.0, 3.0, 6.0, 21.0, -1.0),
            vec![(0.0, 3.0), (6.0, 9.0)]
        );
    }
    #[test]
    fn dashes_cross_connected_segment_endpoints_but_stop_at_trimmed_junctions() {
        let first = dash_intervals_with_endpoint_policy(0.0, 2.0, 3.0, 6.0, 0.0, 1.0, true, true);
        let second = dash_intervals_with_endpoint_policy(0.0, 4.0, 3.0, 6.0, 2.0, 1.0, true, true);
        assert_eq!(first, vec![(0.0, 2.0)]);
        assert_eq!(second, vec![(0.0, 1.0)]);
        assert!(
            (first[0].1 - first[0].0 + second[0].1 - second[0].0 - 3.0).abs() < 1e-5,
            "a 3 m dash split by a road node must remain a full continuous dash"
        );
        assert!(
            dash_intervals_with_endpoint_policy(1.0, 5.0, 3.0, 6.0, 0.0, 1.0, false, false)
                .is_empty(),
            "junction-trimmed dash fragments must remain omitted"
        );
    }
    #[test]
    fn solid_double_dashed_and_none_profiles_keep_distinct_semantics() {
        assert_eq!(marking_laterals("solid", 0.0, 0.22), vec![0.0]);
        assert_eq!(marking_laterals("double", 0.0, 0.22), vec![-0.11, 0.11]);
        assert_eq!(marking_laterals("dashed", 0.0, 0.22), vec![0.0]);
        assert!(marking_laterals("none", 0.0, 0.22).is_empty());
    }
    #[test]
    fn marking_phase_accumulates_across_compatible_connected_segments() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([0.0, 0.0]);
        let b = roads.add_node([10.0, 0.0]);
        let c = roads.add_node([20.0, 0.0]);
        let d = roads.add_node([30.0, 0.0]);
        roads.add_segment(a, b, 0).unwrap();
        let reversed = roads.add_segment(c, b, 0).unwrap();
        roads.add_segment(c, d, 0).unwrap();
        let (base, direction) = super::marking_chain_coordinate(&roads, reversed);
        assert!(
            (base - 20.0).abs() < 1e-4 && direction < 0.0,
            "reversed segment should continue phase from the canonical chain origin"
        );
    }
    #[test]
    fn generated_dash_keeps_its_full_spacing_across_a_short_segment() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([0.0, 0.0]);
        let b = roads.add_node([2.0, 0.0]);
        let c = roads.add_node([10.0, 0.0]);
        roads.add_segment(a, b, 0).unwrap();
        roads.add_segment(b, c, 0).unwrap();
        let mesh = build_road_mesh_data(&roads, &sim::Terrain::default_world(), None);
        assert_eq!(
            mesh.yellow_marking_positions.len(),
            30,
            "both 3 m dashes should remain complete across the 2 m segment boundary"
        );
    }
    #[test]
    fn turnaround_mesh_closes_a_road_end_and_vanishes_when_extended() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([-10.0, 0.0]);
        let b = roads.add_node([10.0, 0.0]);
        roads.add_segment(a, b, 0).unwrap();
        roads.rebuild_adjacency();
        let terrain = sim::Terrain::default_world();
        let reach = |roads: &sim::Roads| {
            build_road_mesh_data(roads, &terrain, None)
                .asphalt_positions
                .iter()
                .fold(f32::MIN, |max, p| max.max(p.x))
        };
        assert!(
            reach(&roads) > 12.0,
            "carriageway should round past the node"
        );

        let c = roads.add_node([30.0, 0.0]);
        roads.add_segment(b, c, 0).unwrap();
        roads.rebuild_adjacency();
        let mesh = build_road_mesh_data(&roads, &terrain, None);
        assert!(
            !mesh
                .asphalt_positions
                .iter()
                .any(|p| (p.x - 10.0).abs() < 3.0 && p.z.abs() < 0.1),
            "the old turnaround hub should be gone"
        );
    }

    #[test]
    fn terrain_blend_strip_follows_the_profile_and_zero_disables_it() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([-10.0, 0.0]);
        let b = roads.add_node([10.0, 0.0]);
        roads.add_segment(a, b, 0).unwrap();
        let terrain = sim::Terrain::default_world();
        let mesh = build_road_mesh_data(&roads, &terrain, None);
        assert!(!mesh.terrain_blend_positions.is_empty());
        assert_eq!(
            mesh.terrain_blend_positions.len(),
            mesh.terrain_blend_normals.len()
        );
        assert_eq!(
            mesh.terrain_blend_positions.len(),
            mesh.terrain_blend_uvs.len()
        );
        assert!(!mesh.terrain_blend_indices.is_empty());
        assert!(
            mesh.terrain_blend_normals
                .iter()
                .all(|normal| { (normal.length() - 1.0).abs() < 1e-4 && normal.y > 0.0 })
        );
        for triangle in mesh.terrain_blend_indices.chunks_exact(3) {
            let a = mesh.terrain_blend_positions[triangle[0] as usize];
            let b = mesh.terrain_blend_positions[triangle[1] as usize];
            let c = mesh.terrain_blend_positions[triangle[2] as usize];
            let cross_y = (b.z - a.z) * (c.x - a.x) - (b.x - a.x) * (c.z - a.z);
            assert!(cross_y < 0.0, "transition faces must point upward");
        }
        for index in (1..mesh.terrain_blend_positions.len()).step_by(2) {
            let outer = mesh.terrain_blend_positions[index];
            assert!(
                (outer.y - 0.012 - terrain.height_at_mesh_surface(outer.x, outer.z)).abs() < 1e-4
            );
        }
        let inner_y = mesh.terrain_blend_positions[0].y;
        let outer_y = mesh.terrain_blend_positions[1].y;
        assert!(inner_y > outer_y, "the strip must slope down to terrain");

        let mut profile = roads.get_profile(0).unwrap().clone();
        profile.terrain_blend_width = 0.0;
        roads.update_profile(0, profile).unwrap();
        let disabled = build_road_mesh_data(&roads, &terrain, None);
        assert!(disabled.terrain_blend_positions.is_empty());
        assert!(disabled.terrain_blend_indices.is_empty());
    }

    #[test]
    fn terrain_blend_continues_around_curved_sidewalk_corners() {
        let mut roads = sim::Roads::default();
        let west = roads.add_node([-30.0, 0.0]);
        let bend = roads.add_node([0.0, 0.0]);
        let north = roads.add_node([0.0, 30.0]);
        roads.add_segment(west, bend, 0).unwrap();
        roads.add_segment(bend, north, 0).unwrap();
        let terrain = sim::Terrain::default_world();
        let corners = roads.junction_corners(bend, &terrain).unwrap();
        let mesh = build_road_mesh_data(&roads, &terrain, None);

        assert!(!corners.is_empty());
        assert!(!mesh.terrain_blend_indices.is_empty());
        assert!(
            corners.iter().any(|corner| {
                corner.walk_outer.iter().any(|point| {
                    let expected_y = point[1] + super::ROAD_OFFSET_Y + corner.curb_height;
                    mesh.terrain_blend_positions.iter().any(|position| {
                        (position.x - point[0]).abs() < 1e-3
                            && (position.y - expected_y).abs() < 1e-3
                            && (position.z - point[2]).abs() < 1e-3
                    })
                })
            }),
            "corner transition strips should share their inner edge with the sidewalk arc"
        );
    }

    #[test]
    fn bend_edge_markings_follow_curved_connectors_between_trimmed_mouths() {
        let mut roads = sim::Roads::default();
        let terrain = sim::Terrain::default_world();
        let west = roads.add_node([-30.0, 0.0]);
        let bend = roads.add_node([0.0, 0.0]);
        let east = roads.add_node([0.0, 30.0]);
        let west_segment = roads.add_segment(west, bend, 0).unwrap();
        let east_segment = roads.add_segment(bend, east, 0).unwrap();
        let geometry =
            super::bend_marking_geometry(&roads, bend, west_segment, east_segment).unwrap();
        let corners = roads.junction_corners(bend, &terrain).unwrap();
        let mesh = build_road_mesh_data(&roads, &terrain, None);
        let (start_base, start_dir) = super::marking_chain_coordinate(&roads, west_segment);
        let (end_base, end_dir) = super::marking_chain_coordinate(&roads, east_segment);
        let marking_path_length = (end_base + end_dir * geometry.end_distance)
            - (start_base + start_dir * geometry.start_distance);
        assert!(
            (marking_path_length.abs() - geometry.length).abs() < 1e-3,
            "dash phase must account for the curved connector length"
        );
        let specs = super::bend_marking_specs(roads.get_profile(0).unwrap());
        let edge_specs: Vec<_> = specs.iter().filter(|spec| spec.family == 0).collect();
        assert_eq!(edge_specs.len(), 2);
        for spec in &edge_specs {
            let (center, _, left, miter) =
                roads.cross_section_frame(west_segment, geometry.start_distance);
            for lateral in [spec.offset - spec.half_width, spec.offset + spec.half_width] {
                let mouth = [
                    center[0] + left[0] * lateral * miter,
                    center[1] + left[1] * lateral * miter,
                ];
                assert!(
                    mesh.marking_positions
                        .iter()
                        .any(|point| (point.x - mouth[0]).abs() < 1e-4
                            && (point.z - mouth[1]).abs() < 1e-4
                            && (point.y - sim::GROUND_LEVEL_M - 0.085).abs() < 1e-4),
                    "approach marking must terminate at its trimmed bend mouth"
                );
            }
        }
        let mut connector_positions = Vec::new();
        let mut connector_normals = Vec::new();
        let mut connector_uvs = Vec::new();
        let mut connector_indices = Vec::new();
        let mut connector_yellow_positions = Vec::new();
        let mut connector_yellow_normals = Vec::new();
        let mut connector_yellow_uvs = Vec::new();
        let mut connector_yellow_indices = Vec::new();
        let (outline, _) = roads.junction_outline(bend).unwrap();
        super::append_bend_markings(
            &roads,
            &terrain,
            bend,
            &corners,
            &mut connector_positions,
            &mut connector_normals,
            &mut connector_uvs,
            &mut connector_indices,
            &mut connector_yellow_positions,
            &mut connector_yellow_normals,
            &mut connector_yellow_uvs,
            &mut connector_yellow_indices,
        );
        let matching_corners: Vec<_> = corners
            .iter()
            .filter(|corner| {
                corner.road_start_segment == west_segment && corner.road_end_segment == east_segment
                    || corner.road_start_segment == east_segment
                        && corner.road_end_segment == west_segment
            })
            .collect();
        assert_eq!(matching_corners.len(), 2);
        for corner in &matching_corners {
            let forward = corner.road_start_segment == west_segment;
            let rows = super::corner_edge_marking_rows(corner, forward, &outline).unwrap();
            let road_samples: Vec<_> = if forward {
                corner.road.iter().collect()
            } else {
                corner.road.iter().rev().collect()
            };
            for (row, road) in rows.iter().zip(road_samples) {
                let road_inset = ((row[0] - road[0]).powi(2) + (row[1] - road[2]).powi(2)).sqrt();
                assert!(
                    (road_inset - 0.16).abs() < 1e-4,
                    "edge marking center should remain 0.16 m inside the roadway boundary"
                );
                for side in [0.075, -0.075] {
                    let x = row[0] + row[2] * side;
                    let z = row[1] + row[3] * side;
                    assert!(
                        connector_positions
                            .iter()
                            .any(|point| (point.x - x).abs() < 1e-4
                                && (point.z - z).abs() < 1e-4
                                && (point.y - row[4]).abs() < 1e-4),
                        "every curb-return sample should carry the aligned edge stripe"
                    );
                }
            }
        }
        assert!(
            !connector_yellow_positions.is_empty(),
            "dashed center markings should continue through the bend patch"
        );
        let point_inside = |point: &godot::builtin::Vector3| {
            let mut inside = false;
            for index in 0..outline.len() {
                let a = outline[index];
                let b = outline[(index + 1) % outline.len()];
                let edge = [b[0] - a[0], b[1] - a[1]];
                let relative = [point.x - a[0], point.z - a[1]];
                let edge_length_sq = edge[0] * edge[0] + edge[1] * edge[1];
                let projection = ((relative[0] * edge[0] + relative[1] * edge[1])
                    / edge_length_sq.max(1e-6))
                .clamp(0.0, 1.0);
                let nearest = [a[0] + edge[0] * projection, a[1] + edge[1] * projection];
                if (point.x - nearest[0]).hypot(point.z - nearest[1]) < 1e-3 {
                    return true;
                }
                if (a[1] > point.z) != (b[1] > point.z)
                    && point.x < (b[0] - a[0]) * (point.z - a[1]) / (b[1] - a[1]) + a[0]
                {
                    inside = !inside;
                }
            }
            inside
        };
        let is_edge_return_point = |point: &godot::builtin::Vector3| {
            matching_corners.iter().any(|corner| {
                let forward = corner.road_start_segment == west_segment;
                super::corner_edge_marking_rows(corner, forward, &outline).is_some_and(|rows| {
                    rows.iter().enumerate().any(|(index, row)| {
                        (index < 2 || index + 2 >= rows.len())
                            && [0.075, -0.075].iter().any(|side| {
                                (point.x - (row[0] + row[2] * side)).abs() < 1e-4
                                    && (point.z - (row[1] + row[3] * side)).abs() < 1e-4
                            })
                    })
                })
            })
        };
        let outside = connector_positions
            .iter()
            .find(|point| !point_inside(point) && !is_edge_return_point(point));
        assert!(
            outside.is_none(),
            "non-edge bend markings must remain within the roadway boundary: {outside:?}"
        );
        assert!(
            connector_yellow_positions.iter().all(point_inside),
            "curved dashed markings must remain within the roadway boundary"
        );
    }

    #[test]
    fn mixed_profile_bend_connects_matching_marking_families() {
        let mut roads = sim::Roads::default();
        let west = roads.add_node([-30.0, 0.0]);
        let bend = roads.add_node([0.0, 0.0]);
        let north = roads.add_node([0.0, 30.0]);
        let west_segment = roads.add_segment(west, bend, 0).unwrap();
        let north_segment = roads.add_segment(bend, north, 1).unwrap();
        assert!(super::bend_marking_geometry(&roads, bend, west_segment, north_segment).is_some());
        let mut positions = Vec::new();
        let mut normals = Vec::new();
        let mut uvs = Vec::new();
        let mut indices = Vec::new();
        let mut yellow_positions = Vec::new();
        let mut yellow_normals = Vec::new();
        let mut yellow_uvs = Vec::new();
        let mut yellow_indices = Vec::new();
        let corners = roads
            .junction_corners(bend, &sim::Terrain::default_world())
            .unwrap_or_default();
        super::append_bend_markings(
            &roads,
            &sim::Terrain::default_world(),
            bend,
            &corners,
            &mut positions,
            &mut normals,
            &mut uvs,
            &mut indices,
            &mut yellow_positions,
            &mut yellow_normals,
            &mut yellow_uvs,
            &mut yellow_indices,
        );
        assert!(
            !positions.is_empty() && !yellow_positions.is_empty(),
            "matching edge and center styles should bridge a mixed-profile bend"
        );
    }

    #[test]
    fn subdegree_bend_emits_mesh_fill_across_the_join() {
        let mut roads = sim::Roads::default();
        let west = roads.add_node([-30.0, 0.0]);
        let bend = roads.add_node([0.0, 0.0]);
        let angle = 0.1f32.to_radians();
        let east = roads.add_node([30.0 * angle.cos(), 30.0 * angle.sin()]);
        roads.add_segment(west, bend, 0).unwrap();
        roads.add_segment(bend, east, 0).unwrap();
        let mesh = build_road_mesh_data(&roads, &sim::Terrain::default_world(), None);
        assert!(
            mesh.asphalt_positions
                .iter()
                .any(|point| point.x.abs() < 1.0
                    && point.z.abs() < 1.0
                    && (point.y - sim::GROUND_LEVEL_M - 0.055).abs() < 1e-4),
            "the shared patch should fill the subdegree road join"
        );
    }

    #[test]
    fn elongated_x_asphalt_stays_inside_the_curb_and_meets_its_foot() {
        let point_inside = |point: [f32; 2], polygon: &[[f32; 2]]| {
            let mut inside = false;
            for i in 0..polygon.len() {
                let a = polygon[i];
                let b = polygon[(i + 1) % polygon.len()];
                let cross = (b[0] - a[0]) * (point[1] - a[1]) - (b[1] - a[1]) * (point[0] - a[0]);
                let dot =
                    (point[0] - a[0]) * (point[0] - b[0]) + (point[1] - a[1]) * (point[1] - b[1]);
                if cross.abs() < 1e-4 && dot <= 1e-4 {
                    return true;
                }
                if (a[1] > point[1]) != (b[1] > point[1])
                    && point[0] < (b[0] - a[0]) * (point[1] - a[1]) / (b[1] - a[1]) + a[0]
                {
                    inside = !inside;
                }
            }
            inside
        };
        let mut roads = sim::Roads::default();
        let center = roads.add_node([0.0, 0.0]);
        for (index, degrees) in [0.0f32, 10.0, 180.0, 190.0].into_iter().enumerate() {
            let angle = degrees.to_radians();
            let end = roads.add_node([60.0 * angle.cos(), 60.0 * angle.sin()]);
            if index % 2 == 0 {
                roads.add_segment(center, end, 0).unwrap();
            } else {
                roads.add_segment(end, center, 0).unwrap();
            }
        }
        let corners = roads
            .junction_corners(center, &sim::Terrain::default_world())
            .unwrap();
        let mut curb_outline = Vec::new();
        for (index, corner) in corners.iter().enumerate() {
            curb_outline.extend(corner.curb_inner.iter().map(|p| [p[0], p[2]]));
            let next = &corners[(index + 1) % corners.len()].curb_inner[0];
            curb_outline.push([next[0], next[2]]);
        }
        let patch = roads
            .junction_triangles(center, &sim::Terrain::default_world())
            .unwrap();
        assert!(
            patch
                .iter()
                .flat_map(|triangle| triangle.positions)
                .all(|p| point_inside([p[0], p[2]], &curb_outline)),
            "intersection asphalt must remain within the curb-foot outline"
        );
        let mesh = build_road_mesh_data(&roads, &sim::Terrain::default_world(), None);
        for curb_point in corners.iter().flat_map(|corner| corner.curb_inner.iter()) {
            let expected = [
                curb_point[0],
                curb_point[1] + super::ROAD_OFFSET_Y,
                curb_point[2],
            ];
            assert!(
                mesh.asphalt_positions
                    .iter()
                    .any(|point| (point.x - expected[0]).abs() < 1e-4
                        && (point.y - expected[1]).abs() < 1e-4
                        && (point.z - expected[2]).abs() < 1e-4),
                "apron asphalt must terminate at the curb foot instead of climbing over it"
            );
        }
    }
}

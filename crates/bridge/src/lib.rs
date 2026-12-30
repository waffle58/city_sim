//crates/bridge/src
mod dead_end_mesh;
mod map_importer;

use godot::classes::Node;
use godot::prelude::*;
use sim::Sim;
use sim::{CurveType, RoadDirection, RoadProfile};
use std::collections::{HashMap, HashSet};

const ROAD_OFFSET_Y: f32 = 0.055;

fn road_grade_normal(
    tangent: [f32; 2],
    before_height: f32,
    after_height: f32,
    sample_distance: f32,
) -> Vector3 {
    let slope = (after_height - before_height) / sample_distance.max(0.001);
    Vector3::new(-slope * tangent[0], 1.0, -slope * tangent[1]).normalized()
}

fn append_terrain_blend_strip(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    seg_id: u32,
    start: f32,
    end: f32,
    inner_offset: f32,
    side_sign: f32,
    width: f32,
    inner_height_offset: f32,
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
) {
    if end <= start || width <= 0.001 {
        return;
    }

    let steps = (((end - start) / 0.5).ceil() as usize).max(1);
    let base = positions.len() as i32;
    for i in 0..=steps {
        let distance = start + (end - start) * i as f32 / steps as f32;
        let (center, _tangent, left, miter_scale) =
            road_cross_section_frame(roads, seg_id, distance);
        let road_height = roads.height_at_distance(seg_id, distance, terrain) + inner_height_offset;
        let inner_x = center[0] + left[0] * inner_offset * miter_scale;
        let inner_z = center[1] + left[1] * inner_offset * miter_scale;
        let outer_offset = inner_offset + side_sign * width;
        let outer_x = center[0] + left[0] * outer_offset * miter_scale;
        let outer_z = center[1] + left[1] * outer_offset * miter_scale;
        let outer_height = terrain.height_at_mesh_surface(outer_x, outer_z) + 0.012;

        positions.push(Vector3::new(inner_x, road_height, inner_z));
        positions.push(Vector3::new(outer_x, outer_height, outer_z));
        uvs.push(Vector2::new(inner_x, inner_z));
        uvs.push(Vector2::new(outer_x, outer_z));
        normals.extend_from_slice(&[Vector3::UP, Vector3::UP]);
    }

    for i in 0..steps {
        let a = base + (i * 2) as i32;
        let b = a + 1;
        let c = a + 2;
        let d = a + 3;
        if side_sign > 0.0 {
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        } else {
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    }

    for i in 0..=steps {
        let index = base as usize + i * 2;
        let previous = if i == 0 { index } else { index - 2 };
        let next = if i == steps { index } else { index + 2 };
        let inner = positions[index];
        let outer = positions[index + 1];
        let along =
            (positions[next] + positions[next + 1] - positions[previous] - positions[previous + 1])
                * 0.5;
        let across = outer - inner;
        let mut normal = across.cross(along);
        if normal.y < 0.0 {
            normal = -normal;
        }
        if normal.length_squared() <= 1e-8 {
            normal = Vector3::UP;
        } else {
            normal = normal.normalized();
        }
        normals[index] = normal;
        normals[index + 1] = normal;
    }
}

/// Emit a quad only when it has a finite, non-degenerate normal.
fn push_quad(
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
    mut q: [Vector3; 4],
) {
    let mut n = (q[2] - q[0]).cross(q[3] - q[1]);
    if !n.is_finite() || n.length_squared() <= 1e-10 {
        return;
    }
    // Flat road/sidewalk quads must face upward. Vertical curb faces retain
    // their horizontal outward normal and are not affected by this correction.
    // Godot ArrayMesh front faces use clockwise screen-space winding.
    // For a top-facing XZ quad this corresponds to a negative Y geometric cross.
    if n.y > 1e-5 {
        q.swap(1, 3);
        n = -n;
    }
    let base = positions.len() as i32;
    // Keep lighting normals upward even though Godot's front-face winding has
    // the opposite cross-product sign in the XZ plane.
    let n = if n.y < -1e-5 {
        -n.normalized()
    } else {
        n.normalized()
    };
    for p in q {
        positions.push(p);
        normals.push(n);
        uvs.push(Vector2::new(p.x, p.z));
    }
    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn push_quad_uv(
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
    mut q: [Vector3; 4],
    mut quad_uv: [Vector2; 4],
) {
    let mut n = (q[2] - q[0]).cross(q[3] - q[1]);
    if !n.is_finite() || n.length_squared() <= 1e-10 {
        return;
    }
    if n.y > 1e-5 {
        q.swap(1, 3);
        quad_uv.swap(1, 3);
        n = -n;
    }
    let base = positions.len() as i32;
    let normal = if n.y < -1e-5 {
        -n.normalized()
    } else {
        n.normalized()
    };
    for i in 0..4 {
        positions.push(q[i]);
        normals.push(normal);
        uvs.push(quad_uv[i]);
    }
    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn push_quad_with_normals_uv(
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
    mut q: [Vector3; 4],
    mut vertex_normals: [Vector3; 4],
    mut quad_uv: [Vector2; 4],
) {
    let face = (q[2] - q[0]).cross(q[3] - q[1]);
    if !face.x.is_finite()
        || !face.y.is_finite()
        || !face.z.is_finite()
        || face.length_squared() <= 1e-10
    {
        return;
    }
    if face.y > 1e-5 {
        q.swap(1, 3);
        vertex_normals.swap(1, 3);
        quad_uv.swap(1, 3);
    }
    let base = positions.len() as i32;
    for i in 0..4 {
        positions.push(q[i]);
        normals.push(vertex_normals[i].normalized());
        uvs.push(quad_uv[i]);
    }
    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

fn road_cross_section_frame(
    roads: &sim::Roads,
    seg_id: u32,
    distance: f32,
) -> ([f32; 2], [f32; 2], [f32; 2], f32) {
    roads.cross_section_frame(seg_id, distance)
}

fn append_marking_quad(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    seg_id: u32,
    distance: f32,
    longitudinal_half_width: f32,
    lateral_min: f32,
    lateral_max: f32,
    height_offset: f32,
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
) {
    if longitudinal_half_width <= 0.0 || lateral_max <= lateral_min {
        return;
    }
    let (center, tangent, left, miter_scale) = road_cross_section_frame(roads, seg_id, distance);
    let height = roads.height_at_distance(seg_id, distance, terrain) + height_offset;
    let base = positions.len() as i32;
    for (along, lateral) in [
        (-longitudinal_half_width, lateral_min),
        (longitudinal_half_width, lateral_min),
        (longitudinal_half_width, lateral_max),
        (-longitudinal_half_width, lateral_max),
    ] {
        let x = center[0] + tangent[0] * along + left[0] * lateral * miter_scale;
        let z = center[1] + tangent[1] * along + left[1] * lateral * miter_scale;
        positions.push(Vector3::new(x, height, z));
        normals.push(Vector3::new(0.0, 1.0, 0.0));
        uvs.push(Vector2::new(x, z));
    }
    indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
}

#[allow(dead_code)]
fn append_crosswalk_markings(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    seg_id: u32,
    center_distance: f32,
    half_carriageway: f32,
    stripe_count: usize,
    height_offset: f32,
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
) {
    // Intersection code chooses center_distance and clips placement to the
    // junction footprint. Bars span the carriageway and repeat along the road.
    let count = stripe_count.max(1);
    let spacing = 0.72;
    for stripe in 0..count {
        let offset = (stripe as f32 - (count - 1) as f32 * 0.5) * spacing;
        append_marking_quad(
            roads,
            terrain,
            seg_id,
            center_distance + offset,
            0.18,
            -half_carriageway,
            half_carriageway,
            height_offset,
            positions,
            normals,
            uvs,
            indices,
        );
    }
}

#[allow(dead_code)]
fn append_lane_arrow_marking(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    seg_id: u32,
    distance: f32,
    height_offset: f32,
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
) {
    // Forward arrow template in road-local coordinates. Future intersection
    // metadata can select direction and choose turn-specific templates.
    let (center, tangent) = roads.centerline_at(seg_id, distance);
    let left = [-tangent[1], tangent[0]];
    let height = roads.height_at_distance(seg_id, distance, terrain) + height_offset;
    let outline = [
        (-1.15, -0.16),
        (0.22, -0.16),
        (0.22, -0.48),
        (1.20, 0.0),
        (0.22, 0.48),
        (0.22, 0.16),
        (-1.15, 0.16),
    ];
    let base = positions.len() as i32;
    positions.push(Vector3::new(center[0], height, center[1]));
    normals.push(Vector3::new(0.0, 1.0, 0.0));
    uvs.push(Vector2::new(center[0], center[1]));
    for (along, lateral) in outline {
        let x = center[0] + tangent[0] * along + left[0] * lateral;
        let z = center[1] + tangent[1] * along + left[1] * lateral;
        positions.push(Vector3::new(x, height, z));
        normals.push(Vector3::new(0.0, 1.0, 0.0));
        uvs.push(Vector2::new(x, z));
    }
    for i in 0..outline.len() {
        let current = base + 1 + i as i32;
        let next = base + 1 + ((i + 1) % outline.len()) as i32;
        indices.extend_from_slice(&[base, current, next]);
    }
}

fn marking_chain_coordinate(roads: &sim::Roads, seg_id: u32) -> (f32, f32) {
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
struct CubicMarkingPath {
    p0: [f32; 2],
    p1: [f32; 2],
    p2: [f32; 2],
    p3: [f32; 2],
}

struct BendMarkingGeometry {
    start_segment: u32,
    end_segment: u32,
    start_distance: f32,
    end_distance: f32,
    start_trim: f32,
    end_trim: f32,
    start_offset_sign: f32,
    end_offset_sign: f32,
    center_path: CubicMarkingPath,
    arc_table: Vec<(f32, f32)>,
    length: f32,
}

struct BendMarkingSpec {
    offset: f32,
    half_width: f32,
    family: u8,
    style: String,
    color: String,
}

fn cubic_marking_point(path: CubicMarkingPath, t: f32) -> [f32; 2] {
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

fn cubic_marking_tangent(path: CubicMarkingPath, t: f32) -> [f32; 2] {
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

fn cubic_marking_path(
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

fn cubic_marking_arc_table(path: CubicMarkingPath) -> Vec<(f32, f32)> {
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

fn cubic_marking_t_at_distance(table: &[(f32, f32)], distance: f32) -> f32 {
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

fn bend_marking_geometry(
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

fn bend_chain_adjustment(roads: &sim::Roads, node_id: u32, a: u32, b: u32) -> f32 {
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

fn push_bend_marking_spec(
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

fn bend_marking_specs(profile: &sim::RoadProfile) -> Vec<BendMarkingSpec> {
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

fn bend_marking_position(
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

fn append_bend_curve_marking(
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

fn corner_edge_marking_rows(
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

fn append_corner_edge_marking(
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

fn append_bend_markings(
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
fn dash_intervals_for_segment(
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

fn dash_intervals_with_endpoint_policy(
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

fn marking_laterals(style: &str, offset: f32, double_spacing: f32) -> Vec<f32> {
    match style {
        "solid" | "dashed" => vec![offset],
        "double" => vec![offset - double_spacing * 0.5, offset + double_spacing * 0.5],
        _ => Vec::new(),
    }
}

#[cfg(test)]
fn full_dash_intervals(start: f32, end: f32, dash_length: f32, period: f32) -> Vec<(f32, f32)> {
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

fn append_marking_pattern(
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

/// Append a polyline as the line-segment pairs the debug overlay draws.
fn push_debug_path(lines: &mut Vec<Vector3>, points: &[[f32; 3]], lift: f32) {
    for pair in points.windows(2) {
        for p in pair {
            lines.push(Vector3::new(p[0], p[1] + lift, p[2]));
        }
    }
}

fn curb_profile_point(t: f32) -> (f32, f32) {
    // The lower bevel rolls roadward before rising into the sidewalk.
    let angle = t.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
    (1.0 - angle.cos(), angle.sin())
}

#[cfg(test)]
mod curb_profile_tests {
    use super::curb_profile_point;
    #[test]
    fn rounded_curb_profile_rolls_roadward_before_reaching_sidewalk() {
        let a = curb_profile_point(0.0);
        let m = curb_profile_point(0.5);
        let b = curb_profile_point(1.0);
        assert!(a.0.abs() < 1e-6 && a.1.abs() < 1e-6);
        assert!(m.0 < 0.5 && m.1 > 0.5);
        assert!((b.0 - 1.0).abs() < 1e-6 && (b.1 - 1.0).abs() < 1e-6);
    }
}
fn curb_profile_normal(lateral: Vector3, width: f32, height: f32, t: f32) -> Vector3 {
    let lateral = lateral.normalized();
    let angle = t * std::f32::consts::FRAC_PI_2;
    (-lateral * (height * angle.cos()) + Vector3::new(0.0, width * angle.sin(), 0.0)).normalized()
}

fn sidewalk_joint_distances(start: f32, end: f32, spacing: f32) -> Vec<f32> {
    if !start.is_finite()
        || !end.is_finite()
        || !spacing.is_finite()
        || spacing <= 0.0
        || end <= start
    {
        return Vec::new();
    }
    let mut distance = (start / spacing).floor() * spacing + spacing;
    let mut joints = Vec::new();
    while distance < end - 1e-4 {
        joints.push(distance);
        distance += spacing;
    }
    joints
}

fn first_corner_joint_offset(start_v: f32, direction: f32, spacing: f32) -> f32 {
    if !start_v.is_finite() || !spacing.is_finite() || spacing <= 0.0 {
        return spacing;
    }
    let offset = if direction >= 0.0 {
        (start_v / spacing).floor() * spacing + spacing - start_v
    } else {
        start_v - ((start_v / spacing).ceil() * spacing - spacing)
    };
    if offset <= 1e-3 { spacing } else { offset }
}

#[cfg(test)]
mod sidewalk_joint_tests {
    use super::{build_road_mesh_data, first_corner_joint_offset, sidewalk_joint_distances};
    #[test]
    fn sidewalk_joints_keep_physical_spacing_and_do_not_land_on_caps() {
        assert_eq!(sidewalk_joint_distances(0.2, 5.0, 1.5), vec![1.5, 3.0, 4.5]);
        assert!(sidewalk_joint_distances(0.0, 1.5, 1.5).is_empty());
        assert!(sidewalk_joint_distances(4.0, 2.0, 1.5).is_empty());
    }
    #[test]
    fn first_corner_joint_offset_aligns_with_approach_grid() {
        assert!((first_corner_joint_offset(37.0, 1.0, 1.5) - 0.5).abs() < 1e-5);
        assert!((first_corner_joint_offset(3.5, -1.0, 1.5) - 0.5).abs() < 1e-5);
        assert!((first_corner_joint_offset(3.0, 1.0, 1.5) - 1.5).abs() < 1e-5);
        assert!((first_corner_joint_offset(3.0, -1.0, 1.5) - 1.5).abs() < 1e-5);
    }
    #[test]
    fn hard_bend_and_intersection_emit_transverse_joints_and_valid_uvs() {
        let terrain = sim::Terrain::default_world();
        // 1) Hard 90-degree two-arm bend.
        let mut bend = sim::Roads::default();
        let west = bend.add_node([-40.0, 0.0]);
        let pivot = bend.add_node([0.0, 0.0]);
        let north = bend.add_node([0.0, 40.0]);
        bend.add_segment(west, pivot, 0).unwrap();
        bend.add_segment(pivot, north, 0).unwrap();
        let corners = bend.junction_corners(pivot, &terrain).unwrap();
        assert_eq!(corners.len(), 2);
        let bend_mesh = build_road_mesh_data(&bend, &terrain, None);
        // Corner transverse joints sit at sidewalk height (ROAD_OFFSET_Y + curb_height + 0.004).
        let profile = bend.get_profile(0).unwrap();
        let joint_y = sim::GROUND_LEVEL_M + 0.055 + profile.curb_height + 0.004;
        let corner_joint_verts = bend_mesh
            .sidewalk_positions
            .iter()
            .filter(|p| {
                (p.y - joint_y).abs() < 0.001
                    && p.x > -10.0
                    && p.x < 10.0
                    && p.z > -10.0
                    && p.z < 10.0
            })
            .count();
        assert!(
            corner_joint_verts >= 8,
            "hard bend corners must emit transverse sidewalk joints, got {corner_joint_verts} verts"
        );

        // 2) 4-arm intersection where every segment starts at the center node (same `at_a` sign).
        let mut cross = sim::Roads::default();
        let c = cross.add_node([0.0, 0.0]);
        for target in [[40.0, 0.0], [0.0, 40.0], [-40.0, 0.0], [0.0, -40.0]] {
            let n = cross.add_node(target);
            cross.add_segment(c, n, 0).unwrap();
        }
        let cross_mesh = build_road_mesh_data(&cross, &terrain, None);
        let cross_joint_verts = cross_mesh
            .sidewalk_positions
            .iter()
            .filter(|p| (p.y - joint_y).abs() < 0.001 && p.x.abs() < 10.0 && p.z.abs() < 10.0)
            .count();
        assert!(
            cross_joint_verts >= 16,
            "4-arm intersection corners must emit transverse joints, got {cross_joint_verts} verts"
        );
        assert!(
            !cross_mesh
                .asphalt_positions
                .iter()
                .any(|p| (p.y - joint_y).abs() < 1e-4),
            "intersection sidewalk joints must not be emitted with asphalt"
        );

        // Verify no sidewalk quad collapses UV width near zero at the apex.
        for tri in cross_mesh.sidewalk_indices.chunks_exact(3) {
            let (i0, i1, i2) = (tri[0] as usize, tri[1] as usize, tri[2] as usize);
            let p0 = cross_mesh.sidewalk_positions[i0];
            let p1 = cross_mesh.sidewalk_positions[i1];
            let p2 = cross_mesh.sidewalk_positions[i2];
            if [p0.y, p1.y, p2.y]
                .iter()
                .all(|y| (*y - joint_y).abs() < 1e-4)
            {
                continue;
            }
            let uv0 = cross_mesh.sidewalk_uvs[i0];
            let uv1 = cross_mesh.sidewalk_uvs[i1];
            let uv2 = cross_mesh.sidewalk_uvs[i2];
            let u_span = uv0.x.max(uv1.x).max(uv2.x) - uv0.x.min(uv1.x).min(uv2.x);
            let v_span = uv0.y.max(uv1.y).max(uv2.y) - uv0.y.min(uv1.y).min(uv2.y);
            let area2 = ((p1 - p0).cross(p2 - p0)).length();
            if area2 > 1e-3 {
                let uv_area =
                    ((uv1.x - uv0.x) * (uv2.y - uv0.y) - (uv2.x - uv0.x) * (uv1.y - uv0.y)).abs();
                assert!(
                    uv_area > 1e-4 && u_span > 0.5 && v_span > 0.01,
                    "degenerate sidewalk UV at apex: p0={p0:?} u_span={u_span} v_span={v_span} uv_area={uv_area}"
                );
            }
        }
    }

    #[test]
    fn straight_sidewalk_joints_do_not_use_the_asphalt_surface_batch() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([0.0, 0.0]);
        let b = roads.add_node([20.0, 0.0]);
        roads.add_segment(a, b, 0).unwrap();
        let mesh = build_road_mesh_data(&roads, &sim::Terrain::default_world(), None);
        let joint_height =
            sim::GROUND_LEVEL_M + 0.055 + roads.get_profile(0).unwrap().curb_height + 0.004;
        assert!(
            mesh.sidewalk_positions
                .iter()
                .any(|p| (p.y - joint_height).abs() < 1e-4),
            "sidewalk slab joints should be emitted with the sidewalk geometry"
        );
        assert!(
            !mesh
                .asphalt_positions
                .iter()
                .any(|p| (p.y - joint_height).abs() < 1e-4),
            "sidewalk-height joints must not be textured as asphalt"
        );
    }
}

fn append_sidewalk_joint(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    seg_id: u32,
    distance: f32,
    inner_offset: f32,
    outer_offset: f32,
    height_offset: f32,
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
) {
    let Some(segment) = roads.get_segment(seg_id) else {
        return;
    };
    let d = distance.clamp(0.0, segment.length);
    let h = roads.height_at_distance(seg_id, d, terrain) + height_offset + 0.004;
    let half_joint = 0.018_f32;
    let point = |along: f32, lateral: f32| {
        let (c, _, l, m) =
            road_cross_section_frame(roads, seg_id, (d + along).clamp(0.0, segment.length));
        Vector3::new(c[0] + l[0] * lateral * m, h, c[1] + l[1] * lateral * m)
    };
    push_quad_uv(
        positions,
        normals,
        uvs,
        indices,
        [
            point(-half_joint, inner_offset),
            point(half_joint, inner_offset),
            point(half_joint, outer_offset),
            point(-half_joint, outer_offset),
        ],
        [
            Vector2::new(inner_offset, d - half_joint),
            Vector2::new(inner_offset, d + half_joint),
            Vector2::new(outer_offset, d + half_joint),
            Vector2::new(outer_offset, d - half_joint),
        ],
    );
}

fn append_sidewalk_joint_pattern(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    seg_id: u32,
    start: f32,
    end: f32,
    inner_offset: f32,
    outer_offset: f32,
    height_offset: f32,
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
) {
    if end <= start || (outer_offset - inner_offset).abs() < 0.25 {
        return;
    }
    // Physical slab module: 1.5 m long with a narrow 36 mm placeholder joint.
    // Joint geometry is separate from sidewalk UVs for a future normal-map detail.
    for d in sidewalk_joint_distances(start, end, 1.5) {
        append_sidewalk_joint(
            roads,
            terrain,
            seg_id,
            d,
            inner_offset,
            outer_offset,
            height_offset,
            positions,
            normals,
            uvs,
            indices,
        );
    }
    // Continuous expansion joint along the curb/sidewalk boundary.
    let steps = (((end - start) / 0.5).ceil() as usize).max(1);
    let sign = if outer_offset >= inner_offset {
        1.0
    } else {
        -1.0
    };
    for i in 0..steps {
        let d0 = start + (end - start) * i as f32 / steps as f32;
        let d1 = start + (end - start) * (i + 1) as f32 / steps as f32;
        let p = |distance: f32, offset: f32| {
            let (c, _, l, m) = road_cross_section_frame(roads, seg_id, distance);
            let h = roads.height_at_distance(seg_id, distance, terrain) + height_offset + 0.004;
            Vector3::new(c[0] + l[0] * offset * m, h, c[1] + l[1] * offset * m)
        };
        push_quad(
            positions,
            normals,
            uvs,
            indices,
            [
                p(d0, inner_offset),
                p(d1, inner_offset),
                p(d1, inner_offset + sign * 0.025),
                p(d0, inner_offset + sign * 0.025),
            ],
        );
    }
}

fn append_curb_strip(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    seg_id: u32,
    start: f32,
    end: f32,
    inner_offset: f32,
    outer_offset: f32,
    side_sign: f32,
    height: f32,
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
) {
    let width = (outer_offset - inner_offset).abs();
    if end <= start || width <= 0.001 || height <= 0.001 {
        return;
    }

    const PROFILE_STEPS: usize = 24;
    let longitudinal_steps = (((end - start) / 0.25).ceil() as usize).max(1);
    let profile_count = PROFILE_STEPS + 1;
    let base = positions.len() as i32;
    for i in 0..=longitudinal_steps {
        let d = start + (end - start) * i as f32 / longitudinal_steps as f32;
        let (center, _tangent, left, miter_scale) = road_cross_section_frame(roads, seg_id, d);
        // The shared bounded frame keeps curb width aligned with road and sidewalk edges.
        let ground = roads.height_at_distance(seg_id, d, terrain) + 0.055;
        for j in 0..=PROFILE_STEPS {
            let (x, y) = curb_profile_point(j as f32 / PROFILE_STEPS as f32);
            let lateral = inner_offset + (outer_offset - inner_offset) * x;
            let p = Vector3::new(
                center[0] + left[0] * lateral * miter_scale,
                ground + height * y,
                center[1] + left[1] * lateral * miter_scale,
            );
            positions.push(p);
            let lateral_dir = Vector3::new(side_sign * left[0], 0.0, side_sign * left[1]);
            normals.push(curb_profile_normal(
                lateral_dir,
                width * miter_scale,
                height,
                j as f32 / PROFILE_STEPS as f32,
            ));
            uvs.push(Vector2::new(d, lateral));
        }
    }
    for i in 0..longitudinal_steps {
        for j in 0..PROFILE_STEPS {
            let a = base + (i * profile_count + j) as i32;
            let b = a + profile_count as i32;
            if side_sign > 0.0 {
                indices.extend_from_slice(&[a, b + 1, a + 1, a, b, b + 1]);
            } else {
                indices.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
            }
        }
    }
}
fn append_sidewalk_end_cap(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    seg_id: u32,
    distance: f32,
    section: sim::RoadSideCrossSection,
    curb_height: f32,
    is_end: bool,
    positions: &mut Vec<Vector3>,
    normals: &mut Vec<Vector3>,
    uvs: &mut Vec<Vector2>,
    indices: &mut Vec<i32>,
) {
    if curb_height <= 0.001 || (section.sidewalk_outer - section.curb_inner).abs() <= 0.001 {
        return;
    }
    let (center, tangent, left, miter_scale) = road_cross_section_frame(roads, seg_id, distance);
    let ground = roads.height_at_distance(seg_id, distance, terrain) + 0.055;
    let normal_sign = if is_end { 1.0 } else { -1.0 };
    let normal = Vector3::new(tangent[0] * normal_sign, 0.0, tangent[1] * normal_sign);
    let base = positions.len() as i32;
    for (lateral, y) in [
        (section.curb_inner, ground),
        (section.sidewalk_outer, ground),
        (section.sidewalk_outer, ground + curb_height),
        (section.curb_inner, ground + curb_height),
    ] {
        positions.push(Vector3::new(
            center[0] + left[0] * lateral * miter_scale,
            y,
            center[1] + left[1] * lateral * miter_scale,
        ));
        normals.push(normal);
        uvs.push(Vector2::new(lateral, y));
    }
    if (is_end && section.side == 1) || (!is_end && section.side == 0) {
        indices.extend_from_slice(&[base, base + 2, base + 1, base, base + 3, base + 2]);
    } else {
        indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

#[derive(Debug)]
struct SunFieldJob {
    request_id: i64,
    width: usize,
    height: usize,
    cell_size: f32,
    origin: [f32; 2],
    heights: Vec<f32>,
    sun_direction: [f32; 2],
    sun_elevation: f32,
    terrain_revision: u32,
    site_count: u32,
    caster_revision: u32,
}

struct SunFieldResult {
    request_id: i64,
    width: usize,
    height: usize,
    cell_size: f32,
    origin: [f32; 2],
    terrain_revision: u32,
    site_count: u32,
    caster_revision: u32,
    shadow_depths: Vec<f32>,
    shadowed_cells: usize,
    max_shadow_depth: f32,
    error: Option<String>,
}

fn run_sunfield_worker(
    requests: std::sync::mpsc::Receiver<SunFieldJob>,
    results: std::sync::mpsc::Sender<SunFieldResult>,
) {
    use std::sync::mpsc::TryRecvError;
    while let Ok(mut job) = requests.recv() {
        // Coalesce queued work: only spend CPU on the newest requested sun
        // direction/geometry snapshot when several requests arrived in a row.
        loop {
            match requests.try_recv() {
                Ok(newest) => job = newest,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let result = match sim::SunField::new(
            job.width,
            job.height,
            job.cell_size,
            job.origin,
            job.heights,
        ) {
            Ok(mut field) => {
                // Snapshot receiver heights before rebuild mutably borrows the field.
                match field.rebuild(job.sun_direction, job.sun_elevation) {
                    Ok(_) => {
                        // Export receiver-relative depth to avoid mixing texture
                        // interpolation with the terrain mesh's interpolation.
                        let shadow_depths = field.shadow_depths();
                        let mut shadowed_cells = 0usize;
                        let mut max_shadow_depth = 0.0f32;
                        for depth in &shadow_depths {
                            if *depth > 0.24 {
                                shadowed_cells += 1;
                            }
                            max_shadow_depth = max_shadow_depth.max(*depth);
                        }
                        SunFieldResult {
                            request_id: job.request_id,
                            width: job.width,
                            height: job.height,
                            cell_size: job.cell_size,
                            origin: job.origin,
                            terrain_revision: job.terrain_revision,
                            site_count: job.site_count,
                            caster_revision: job.caster_revision,
                            shadow_depths,
                            shadowed_cells,
                            max_shadow_depth,
                            error: None,
                        }
                    }
                    Err(error) => SunFieldResult {
                        request_id: job.request_id,
                        width: job.width,
                        height: job.height,
                        cell_size: job.cell_size,
                        origin: job.origin,
                        terrain_revision: job.terrain_revision,
                        site_count: job.site_count,
                        caster_revision: job.caster_revision,
                        shadow_depths: Vec::new(),
                        shadowed_cells: 0,
                        max_shadow_depth: 0.0,
                        error: Some(error.to_string()),
                    },
                }
            }
            Err(error) => SunFieldResult {
                request_id: job.request_id,
                width: job.width,
                height: job.height,
                cell_size: job.cell_size,
                origin: job.origin,
                terrain_revision: job.terrain_revision,
                site_count: job.site_count,
                caster_revision: job.caster_revision,
                shadow_depths: Vec::new(),
                shadowed_cells: 0,
                max_shadow_depth: 0.0,
                error: Some(error.to_string()),
            },
        };
        if results.send(result).is_err() {
            return;
        }
    }
}

fn generate_surface_tangents(
    positions: &[Vector3],
    normals: &[Vector3],
    uvs: &[Vector2],
    indices: &[i32],
) -> Vec<f32> {
    if positions.is_empty() || normals.len() != positions.len() || uvs.len() != positions.len() {
        return Vec::new();
    }
    let mut tangent_sum = vec![Vector3::new(0.0, 0.0, 0.0); positions.len()];
    let mut bitangent_sum = vec![Vector3::new(0.0, 0.0, 0.0); positions.len()];
    for tri in indices.chunks_exact(3) {
        let ids = [tri[0], tri[1], tri[2]];
        if ids
            .iter()
            .any(|&id| id < 0 || id as usize >= positions.len())
        {
            continue;
        }
        let i0 = ids[0] as usize;
        let i1 = ids[1] as usize;
        let i2 = ids[2] as usize;
        let e1 = positions[i1] - positions[i0];
        let e2 = positions[i2] - positions[i0];
        let du1 = uvs[i1].x - uvs[i0].x;
        let dv1 = uvs[i1].y - uvs[i0].y;
        let du2 = uvs[i2].x - uvs[i0].x;
        let dv2 = uvs[i2].y - uvs[i0].y;
        let determinant = du1 * dv2 - du2 * dv1;
        if !determinant.is_finite() || determinant.abs() < 1e-8 {
            continue;
        }
        let reciprocal = 1.0 / determinant;
        let tangent = (e1 * dv2 - e2 * dv1) * reciprocal;
        let bitangent = (e2 * du1 - e1 * du2) * reciprocal;
        if !tangent.x.is_finite()
            || !tangent.y.is_finite()
            || !tangent.z.is_finite()
            || !bitangent.x.is_finite()
            || !bitangent.y.is_finite()
            || !bitangent.z.is_finite()
        {
            continue;
        }
        for index in [i0, i1, i2] {
            tangent_sum[index] += tangent;
            bitangent_sum[index] += bitangent;
        }
    }
    let mut output = Vec::with_capacity(positions.len() * 4);
    for i in 0..positions.len() {
        let normal = if normals[i].length_squared() > 1e-10 {
            normals[i].normalized()
        } else {
            Vector3::new(0.0, 1.0, 0.0)
        };
        let projected = tangent_sum[i] - normal * normal.dot(tangent_sum[i]);
        let tangent = if projected.length_squared() > 1e-10 {
            projected.normalized()
        } else {
            let axis = if normal.y.abs() < 0.9 {
                Vector3::new(0.0, 1.0, 0.0)
            } else {
                Vector3::new(1.0, 0.0, 0.0)
            };
            normal.cross(axis).normalized()
        };
        let handedness = if normal.cross(tangent).dot(bitangent_sum[i]) < 0.0 {
            -1.0
        } else {
            1.0
        };
        output.extend_from_slice(&[tangent.x, tangent.y, tangent.z, handedness]);
    }
    output
}

#[cfg(test)]
mod road_tangent_tests {
    use super::*;

    #[test]
    fn worker_tangents_are_finite_orthogonal_and_four_components_per_vertex() {
        let positions = [
            Vector3::new(0.0, 0.0, 0.0),
            Vector3::new(1.0, 0.0, 0.0),
            Vector3::new(0.0, 0.0, 1.0),
        ];
        let normals = [Vector3::new(0.0, 1.0, 0.0); 3];
        let uvs = [
            Vector2::new(0.0, 0.0),
            Vector2::new(1.0, 0.0),
            Vector2::new(0.0, 1.0),
        ];
        let tangents = generate_surface_tangents(&positions, &normals, &uvs, &[0, 1, 2]);
        assert_eq!(tangents.len(), 12);
        for tangent in tangents.chunks_exact(4) {
            assert!(tangent.iter().all(|value| value.is_finite()));
            assert!((tangent[1]).abs() < 1e-5);
            assert!(
                (tangent[0] * tangent[0] + tangent[1] * tangent[1] + tangent[2] * tangent[2] - 1.0)
                    .abs()
                    < 1e-5
            );
            assert!(tangent[3].abs() == 1.0);
        }
    }
}

#[derive(Default)]
struct RoadMeshData {
    asphalt_positions: Vec<Vector3>,
    asphalt_normals: Vec<Vector3>,
    asphalt_uvs: Vec<Vector2>,
    asphalt_indices: Vec<i32>,
    asphalt_tangents: Vec<f32>,
    concrete_positions: Vec<Vector3>,
    concrete_normals: Vec<Vector3>,
    concrete_uvs: Vec<Vector2>,
    concrete_indices: Vec<i32>,
    concrete_tangents: Vec<f32>,
    sidewalk_positions: Vec<Vector3>,
    sidewalk_normals: Vec<Vector3>,
    sidewalk_uvs: Vec<Vector2>,
    sidewalk_indices: Vec<i32>,
    sidewalk_tangents: Vec<f32>,
    terrain_blend_positions: Vec<Vector3>,
    terrain_blend_normals: Vec<Vector3>,
    terrain_blend_uvs: Vec<Vector2>,
    terrain_blend_indices: Vec<i32>,
    marking_positions: Vec<Vector3>,
    marking_normals: Vec<Vector3>,
    marking_uvs: Vec<Vector2>,
    marking_indices: Vec<i32>,
    marking_tangents: Vec<f32>,
    yellow_marking_positions: Vec<Vector3>,
    yellow_marking_normals: Vec<Vector3>,
    yellow_marking_uvs: Vec<Vector2>,
    yellow_marking_indices: Vec<i32>,
    yellow_marking_tangents: Vec<f32>,
    sidewalk_cap_positions: Vec<Vector3>,
    sidewalk_cap_normals: Vec<Vector3>,
    sidewalk_cap_uvs: Vec<Vector2>,
    sidewalk_cap_indices: Vec<i32>,
}
struct RoadMeshJob {
    revision: u64,
    roads: sim::Roads,
    terrain: sim::Terrain,
    known_signatures: HashMap<(i32, i32), u64>,
}
struct RoadMeshChunk {
    x: i32,
    z: i32,
    signature: u64,
    data: RoadMeshData,
}
struct RoadMeshResult {
    revision: u64,
    duration_ms: f64,
    chunks: Vec<RoadMeshChunk>,
    removed: Vec<(i32, i32)>,
}

fn build_road_mesh_data(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    chunk_filter: Option<(i32, i32)>,
) -> RoadMeshData {
    let _profile_scope = sim::ProfileScope::new("RustWorker/build_road_mesh_data");
    let mut asphalt_positions: Vec<Vector3> = Vec::new();
    let mut asphalt_normals: Vec<Vector3> = Vec::new();
    let mut asphalt_uvs: Vec<Vector2> = Vec::new();
    let mut asphalt_indices: Vec<i32> = Vec::new();
    let mut concrete_positions: Vec<Vector3> = Vec::new();
    let mut concrete_normals: Vec<Vector3> = Vec::new();
    let mut concrete_uvs: Vec<Vector2> = Vec::new();
    let mut concrete_indices: Vec<i32> = Vec::new();
    let mut sidewalk_positions: Vec<Vector3> = Vec::new();
    let mut sidewalk_normals: Vec<Vector3> = Vec::new();
    let mut sidewalk_uvs: Vec<Vector2> = Vec::new();
    let mut sidewalk_indices: Vec<i32> = Vec::new();
    let mut terrain_blend_positions: Vec<Vector3> = Vec::new();
    let mut terrain_blend_normals: Vec<Vector3> = Vec::new();
    let mut terrain_blend_uvs: Vec<Vector2> = Vec::new();
    let mut terrain_blend_indices: Vec<i32> = Vec::new();
    let mut marking_positions: Vec<Vector3> = Vec::new();
    let mut marking_normals: Vec<Vector3> = Vec::new();
    let mut marking_uvs: Vec<Vector2> = Vec::new();
    let mut marking_indices: Vec<i32> = Vec::new();
    let mut yellow_marking_positions: Vec<Vector3> = Vec::new();
    let mut yellow_marking_normals: Vec<Vector3> = Vec::new();
    let mut yellow_marking_uvs: Vec<Vector2> = Vec::new();
    let mut yellow_marking_indices: Vec<i32> = Vec::new();
    let mut sidewalk_cap_positions: Vec<Vector3> = Vec::new();
    let mut sidewalk_cap_normals: Vec<Vector3> = Vec::new();
    let mut sidewalk_cap_uvs: Vec<Vector2> = Vec::new();
    let mut sidewalk_cap_indices: Vec<i32> = Vec::new();

    // Build junction geometry before trimming approach segments. A segment may
    // only be shortened when its replacement surface was successfully built.
    let mut junction_triangles = Vec::new();
    let mut junction_corners = Vec::new();
    let mut road_trim_nodes = HashSet::new();
    let mut sidewalk_trim_nodes = HashSet::new();
    let selected_segment_ids: Vec<u32> = if let Some(key) = chunk_filter {
        let min = [
            key.0 as f32 * ROAD_RENDER_CHUNK_SIZE,
            key.1 as f32 * ROAD_RENDER_CHUNK_SIZE,
        ];
        let max = [
            min[0] + ROAD_RENDER_CHUNK_SIZE,
            min[1] + ROAD_RENDER_CHUNK_SIZE,
        ];
        roads
            .segment_ids_in_aabb([min[0] - 0.5, min[1] - 0.5], [max[0] + 0.5, max[1] + 0.5])
            .into_iter()
            .filter(|segment_id| {
                roads.get_segment(*segment_id).is_some_and(|segment| {
                    road_chunk_key(roads.centerline_at(segment.id, segment.length * 0.5).0) == key
                })
            })
            .collect()
    } else {
        roads.segments.iter().map(|segment| segment.id).collect()
    };
    let selected_endpoints: HashSet<u32> = selected_segment_ids
        .iter()
        .filter_map(|segment_id| {
            roads
                .get_segment(*segment_id)
                .map(|segment| [segment.a, segment.b])
        })
        .flatten()
        .collect();
    let node_ids: Vec<u32> = if let Some(key) = chunk_filter {
        let min = [
            key.0 as f32 * ROAD_RENDER_CHUNK_SIZE,
            key.1 as f32 * ROAD_RENDER_CHUNK_SIZE,
        ];
        let max = [
            min[0] + ROAD_RENDER_CHUNK_SIZE,
            min[1] + ROAD_RENDER_CHUNK_SIZE,
        ];
        let mut ids: HashSet<u32> = roads
            .node_ids_in_aabb(min, max)
            .into_iter()
            .filter(|node_id| {
                roads
                    .get_node(*node_id)
                    .is_some_and(|node| road_chunk_key(node.pos) == key)
            })
            .collect();
        ids.extend(selected_endpoints.iter().copied());
        let mut ordered: Vec<u32> = ids.into_iter().collect();
        ordered.sort_unstable();
        ordered
    } else {
        roads.nodes.iter().map(|node| node.id).collect()
    };
    for node_id in node_ids {
        let Some(node) = roads.get_node(node_id) else {
            continue;
        };
        let owns_patch = chunk_filter.map_or(true, |key| road_chunk_key(node.pos) == key);
        let needed_for_trim = chunk_filter.map_or(true, |_| selected_endpoints.contains(&node.id));
        if !owns_patch && !needed_for_trim {
            continue;
        }
        if let Some(triangles) = roads.junction_triangles(node.id, terrain) {
            if !triangles.is_empty() {
                road_trim_nodes.insert(node.id);
                if owns_patch {
                    junction_triangles.extend(triangles);
                }
            }
        }
        if let Some(corners) = roads.junction_corners(node.id, terrain) {
            sidewalk_trim_nodes.insert(node.id);
            if owns_patch {
                junction_corners.extend(corners);
            }
        }
    }

    const STEP: f32 = 0.5;

    // Append one ribbon strip. UVs are metric road-local coordinates; directional
    // sidewalk brushing swaps the axes so brush strokes run across the path.
    let append_strip = |positions: &mut Vec<Vector3>,
                        normals: &mut Vec<Vector3>,
                        uvs: &mut Vec<Vector2>,
                        indices: &mut Vec<i32>,
                        seg_id: u32,
                        start_d: f32,
                        end_d: f32,
                        left_offset: f32,
                        right_offset: f32,
                        height_offset: f32,
                        rotate_uv_for_brush: bool,
                        world_projected_uv: bool| {
        if end_d <= start_d {
            return;
        }
        let n = (((end_d - start_d) / STEP).ceil() as usize).max(1);
        let base = positions.len() as i32;
        for i in 0..=n {
            let d = start_d + (end_d - start_d) * i as f32 / n as f32;
            let (center, tangent, left, miter_scale) = road_cross_section_frame(roads, seg_id, d);
            let h = roads.height_at_distance(seg_id, d, terrain) + height_offset;
            let slope_step = 0.25_f32;
            let sample_start = (d - slope_step).max(start_d);
            let sample_end = (d + slope_step).min(end_d);
            let before_h = roads.height_at_distance(seg_id, sample_start, terrain);
            let after_h = roads.height_at_distance(seg_id, sample_end, terrain);
            let normal = road_grade_normal(tangent, before_h, after_h, sample_end - sample_start);
            let left_x = center[0] + left[0] * left_offset * miter_scale;
            let left_z = center[1] + left[1] * left_offset * miter_scale;
            positions.push(Vector3::new(left_x, h, left_z));
            normals.push(normal);
            uvs.push(if world_projected_uv {
                Vector2::new(left_x, left_z)
            } else if rotate_uv_for_brush {
                Vector2::new(left_offset, d)
            } else {
                Vector2::new(d, left_offset)
            });
            let right_x = center[0] + left[0] * right_offset * miter_scale;
            let right_z = center[1] + left[1] * right_offset * miter_scale;
            positions.push(Vector3::new(right_x, h, right_z));
            normals.push(normal);
            uvs.push(if world_projected_uv {
                Vector2::new(right_x, right_z)
            } else if rotate_uv_for_brush {
                Vector2::new(right_offset, d)
            } else {
                Vector2::new(d, right_offset)
            });
        }
        for i in 0..n {
            let a = base + i as i32 * 2;
            let b = a + 1;
            let c = a + 2;
            let d = a + 3;
            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
    };

    for segment_id in selected_segment_ids {
        let Some(seg) = roads.get_segment(segment_id) else {
            continue;
        };
        // Full junction patches own their footprint. Trim every road layer
        // at the actual centerline/convex-footprint exit, independently at
        // each endpoint; two-arm bends return zero trim.
        let start_trim = if road_trim_nodes.contains(&seg.a) {
            roads.junction_trim_distance(seg.a, seg.id).unwrap_or(0.0)
        } else {
            0.0
        };
        let end_trim = if road_trim_nodes.contains(&seg.b) {
            roads.junction_trim_distance(seg.b, seg.id).unwrap_or(0.0)
        } else {
            0.0
        };
        let geometry_start = start_trim.min(seg.length);
        let geometry_end = (seg.length - end_trim).max(geometry_start);
        let sidewalk_start_trim_left = if sidewalk_trim_nodes.contains(&seg.a) {
            roads
                .junction_sidewalk_trim_distance(seg.a, seg.id, 0)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let sidewalk_end_trim_left = if sidewalk_trim_nodes.contains(&seg.b) {
            roads
                .junction_sidewalk_trim_distance(seg.b, seg.id, 0)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let sidewalk_start_trim_right = if sidewalk_trim_nodes.contains(&seg.a) {
            roads
                .junction_sidewalk_trim_distance(seg.a, seg.id, 1)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let sidewalk_end_trim_right = if sidewalk_trim_nodes.contains(&seg.b) {
            roads
                .junction_sidewalk_trim_distance(seg.b, seg.id, 1)
                .unwrap_or(0.0)
        } else {
            0.0
        };
        let sidewalk_left_start = sidewalk_start_trim_left.min(seg.length);
        let sidewalk_left_end = (seg.length - sidewalk_end_trim_left).max(sidewalk_left_start);
        let sidewalk_right_start = sidewalk_start_trim_right.min(seg.length);
        let sidewalk_right_end = (seg.length - sidewalk_end_trim_right).max(sidewalk_right_start);
        let Some(profile) = roads.get_profile(seg.profile_id) else {
            continue;
        };
        if seg.length <= 0.0 {
            continue;
        }
        let left_lanes = profile.lane_count_on(0);
        let right_lanes = profile.lane_count_on(1);
        let left_section = profile.cross_section_on(0);
        let right_section = profile.cross_section_on(1);
        let left_carriageway = left_section.carriageway_edge;
        let right_carriageway = -right_section.carriageway_edge;
        let left_sidewalk = profile.sidewalk_width_on(0);
        let right_sidewalk = profile.sidewalk_width_on(1);
        let left_curb_width = (left_section.curb_outer - left_section.curb_inner).abs();
        let right_curb_width = (right_section.curb_outer - right_section.curb_inner).abs();

        if profile.surface == "concrete" {
            append_strip(
                &mut concrete_positions,
                &mut concrete_normals,
                &mut concrete_uvs,
                &mut concrete_indices,
                seg.id,
                geometry_start,
                geometry_end,
                left_carriageway,
                -right_carriageway,
                ROAD_OFFSET_Y,
                false,
                false,
            );
        } else {
            append_strip(
                &mut asphalt_positions,
                &mut asphalt_normals,
                &mut asphalt_uvs,
                &mut asphalt_indices,
                seg.id,
                geometry_start,
                geometry_end,
                left_carriageway,
                -right_carriageway,
                ROAD_OFFSET_Y,
                false,
                true,
            );
        }

        // Shoulders remain flat for now; the sidewalk curb is a separate
        // extruded strip so it can later be replaced by a full road cross-section.
        append_strip(
            &mut concrete_positions,
            &mut concrete_normals,
            &mut concrete_uvs,
            &mut concrete_indices,
            seg.id,
            geometry_start,
            geometry_end,
            left_section.shoulder_outer,
            left_section.shoulder_inner,
            ROAD_OFFSET_Y + 0.002,
            false,
            false,
        );
        append_strip(
            &mut concrete_positions,
            &mut concrete_normals,
            &mut concrete_uvs,
            &mut concrete_indices,
            seg.id,
            geometry_start,
            geometry_end,
            right_section.shoulder_inner,
            right_section.shoulder_outer,
            ROAD_OFFSET_Y + 0.002,
            false,
            false,
        );

        if left_curb_width > 0.0 && profile.curb_height > 0.0 {
            append_curb_strip(
                roads,
                terrain,
                seg.id,
                sidewalk_left_start,
                sidewalk_left_end,
                left_section.curb_inner,
                left_section.curb_outer,
                1.0,
                profile.curb_height,
                &mut concrete_positions,
                &mut concrete_normals,
                &mut concrete_uvs,
                &mut concrete_indices,
            );
        }
        if right_curb_width > 0.0 && profile.curb_height > 0.0 {
            append_curb_strip(
                roads,
                terrain,
                seg.id,
                sidewalk_right_start,
                sidewalk_right_end,
                right_section.curb_inner,
                right_section.curb_outer,
                -1.0,
                profile.curb_height,
                &mut concrete_positions,
                &mut concrete_normals,
                &mut concrete_uvs,
                &mut concrete_indices,
            );
        }

        let start_dead_end = roads.dead_end(seg.a, terrain);
        let end_dead_end = roads.dead_end(seg.b, terrain);
        for end in [start_dead_end, end_dead_end].iter().flatten() {
            let (surface_positions, surface_normals, surface_uvs, surface_indices) =
                if profile.surface == "concrete" {
                    (
                        &mut concrete_positions,
                        &mut concrete_normals,
                        &mut concrete_uvs,
                        &mut concrete_indices,
                    )
                } else {
                    (
                        &mut asphalt_positions,
                        &mut asphalt_normals,
                        &mut asphalt_uvs,
                        &mut asphalt_indices,
                    )
                };
            let mut carriageway = dead_end_mesh::Batch {
                positions: surface_positions,
                normals: surface_normals,
                uvs: surface_uvs,
                indices: surface_indices,
            };
            // Concrete is shared by several layers, so those are built apart.
            let mut concrete = dead_end_mesh::Mesh::default();
            let (line_positions, line_normals, line_uvs, line_indices) =
                if profile.edge_marking_color == "yellow" {
                    (
                        &mut yellow_marking_positions,
                        &mut yellow_marking_normals,
                        &mut yellow_marking_uvs,
                        &mut yellow_marking_indices,
                    )
                } else {
                    (
                        &mut marking_positions,
                        &mut marking_normals,
                        &mut marking_uvs,
                        &mut marking_indices,
                    )
                };
            dead_end_mesh::append(
                end,
                profile,
                terrain,
                &mut dead_end_mesh::Batches {
                    carriageway: carriageway.reborrow(),
                    concrete: concrete.batch(),
                    sidewalk: dead_end_mesh::Batch {
                        positions: &mut sidewalk_positions,
                        normals: &mut sidewalk_normals,
                        uvs: &mut sidewalk_uvs,
                        indices: &mut sidewalk_indices,
                    },
                    blend: dead_end_mesh::Batch {
                        positions: &mut terrain_blend_positions,
                        normals: &mut terrain_blend_normals,
                        uvs: &mut terrain_blend_uvs,
                        indices: &mut terrain_blend_indices,
                    },
                    edge_line: dead_end_mesh::Batch {
                        positions: line_positions,
                        normals: line_normals,
                        uvs: line_uvs,
                        indices: line_indices,
                    },
                },
            );
            concrete.append_to(
                &mut concrete_positions,
                &mut concrete_normals,
                &mut concrete_uvs,
                &mut concrete_indices,
            );
        }

        let left_walk_inner = left_section.sidewalk_inner;
        let left_walk_outer = left_section.sidewalk_outer;
        if (left_walk_outer - left_walk_inner).abs() > 0.001 {
            append_strip(
                &mut sidewalk_positions,
                &mut sidewalk_normals,
                &mut sidewalk_uvs,
                &mut sidewalk_indices,
                seg.id,
                sidewalk_left_start,
                sidewalk_left_end,
                left_walk_outer,
                left_walk_inner,
                ROAD_OFFSET_Y + profile.curb_height,
                true,
                false,
            );
            append_sidewalk_joint_pattern(
                roads,
                terrain,
                seg.id,
                sidewalk_left_start,
                sidewalk_left_end,
                left_walk_inner,
                left_walk_outer,
                ROAD_OFFSET_Y + profile.curb_height,
                &mut sidewalk_positions,
                &mut sidewalk_normals,
                &mut sidewalk_uvs,
                &mut sidewalk_indices,
            );
        }
        let right_walk_inner = right_section.sidewalk_inner;
        let right_walk_outer = right_section.sidewalk_outer;
        if (right_walk_outer - right_walk_inner).abs() > 0.001 {
            append_strip(
                &mut sidewalk_positions,
                &mut sidewalk_normals,
                &mut sidewalk_uvs,
                &mut sidewalk_indices,
                seg.id,
                sidewalk_right_start,
                sidewalk_right_end,
                right_walk_inner,
                right_walk_outer,
                ROAD_OFFSET_Y + profile.curb_height,
                true,
                false,
            );
            append_sidewalk_joint_pattern(
                roads,
                terrain,
                seg.id,
                sidewalk_right_start,
                sidewalk_right_end,
                right_walk_inner,
                right_walk_outer,
                ROAD_OFFSET_Y + profile.curb_height,
                &mut sidewalk_positions,
                &mut sidewalk_normals,
                &mut sidewalk_uvs,
                &mut sidewalk_indices,
            );
        }

        for (section, start, end) in [
            (left_section, sidewalk_left_start, sidewalk_left_end),
            (right_section, sidewalk_right_start, sidewalk_right_end),
        ] {
            append_terrain_blend_strip(
                roads,
                terrain,
                seg.id,
                start,
                end,
                section.sidewalk_outer,
                section.sign,
                profile.terrain_blend_width,
                ROAD_OFFSET_Y + profile.curb_height,
                &mut terrain_blend_positions,
                &mut terrain_blend_normals,
                &mut terrain_blend_uvs,
                &mut terrain_blend_indices,
            );
        }

        for (width, section, start_trim, end_trim) in [
            (
                left_sidewalk,
                left_section,
                sidewalk_start_trim_left,
                sidewalk_end_trim_left,
            ),
            (
                right_sidewalk,
                right_section,
                sidewalk_start_trim_right,
                sidewalk_end_trim_right,
            ),
        ] {
            if width <= 0.001 || start_trim != 0.0 || end_trim != 0.0 {
                continue;
            }
            // A dead end's turnaround continues the sidewalk instead.
            for (distance, is_end, turnaround) in [
                (geometry_start, false, start_dead_end),
                (geometry_end, true, end_dead_end),
            ] {
                if turnaround.is_some() {
                    continue;
                }
                append_sidewalk_end_cap(
                    roads,
                    terrain,
                    seg.id,
                    distance,
                    section,
                    profile.curb_height,
                    is_end,
                    &mut sidewalk_cap_positions,
                    &mut sidewalk_cap_normals,
                    &mut sidewalk_cap_uvs,
                    &mut sidewalk_cap_indices,
                );
            }
        }

        // Keep the marking geometry independent from asphalt. A profile
        // chooses style and color for each marking family.
        // Markings share the same trimmed mouths as the road surface;
        // curved connectors fill the bend patch after all approaches are built.
        let line_start = geometry_start;
        let line_end = geometry_end;
        macro_rules! add_marking {
            ($start:expr, $end:expr, $style:expr, $color:expr, $offset:expr, $half:expr) => {{
                if $color == "yellow" {
                    append_marking_pattern(
                        roads,
                        terrain,
                        seg.id,
                        $start,
                        $end,
                        $offset,
                        $half,
                        $style,
                        &mut yellow_marking_positions,
                        &mut yellow_marking_normals,
                        &mut yellow_marking_uvs,
                        &mut yellow_marking_indices,
                    );
                } else {
                    append_marking_pattern(
                        roads,
                        terrain,
                        seg.id,
                        $start,
                        $end,
                        $offset,
                        $half,
                        $style,
                        &mut marking_positions,
                        &mut marking_normals,
                        &mut marking_uvs,
                        &mut marking_indices,
                    );
                }
            }};
        }

        // Solid edge lines are retained independently of the center/lane pattern.
        if left_carriageway > 0.1 {
            add_marking!(
                line_start,
                line_end,
                "solid",
                profile.edge_marking_color.as_str(),
                left_carriageway - 0.16,
                0.075
            );
        }
        if right_carriageway > 0.1 {
            add_marking!(
                line_start,
                line_end,
                "solid",
                profile.edge_marking_color.as_str(),
                -(right_carriageway - 0.16),
                0.075
            );
        }

        // A center separator only exists when both directional carriageways exist.
        if left_lanes > 0 && right_lanes > 0 {
            add_marking!(
                line_start,
                line_end,
                profile.center_marking_style.as_str(),
                profile.center_marking_color.as_str(),
                0.0,
                0.06
            );
        }

        // Lane dividers are generated separately on each side. One-lane
        // one-way roads naturally have no center or internal divider.
        for (side, count) in [(0u8, left_lanes), (1u8, right_lanes)] {
            for boundary in 1..count {
                let offset = if side == 0 {
                    boundary as f32 * profile.lane_width()
                } else {
                    -(boundary as f32) * profile.lane_width()
                };
                add_marking!(
                    line_start,
                    line_end,
                    profile.lane_marking_style.as_str(),
                    profile.lane_marking_color.as_str(),
                    offset,
                    0.055
                );
            }
        }
    }

    for node_id in road_trim_nodes.iter().copied() {
        if !roads.is_two_arm_bend(node_id)
            || chunk_filter.is_some_and(|key| {
                roads
                    .get_node(node_id)
                    .map_or(true, |node| road_chunk_key(node.pos) != key)
            })
        {
            continue;
        }
        append_bend_markings(
            roads,
            terrain,
            node_id,
            &junction_corners,
            &mut marking_positions,
            &mut marking_normals,
            &mut marking_uvs,
            &mut marking_indices,
            &mut yellow_marking_positions,
            &mut yellow_marking_normals,
            &mut yellow_marking_uvs,
            &mut yellow_marking_indices,
        );
    }

    // Rust supplies material-owned, graded triangles. Existing material
    // batches remain unchanged; future surface IDs remain data-driven in sim.
    // Until a renderer material is registered, unknown IDs display as asphalt.
    // Render the same junction geometry whose successful construction enabled
    // the approach trims above. This keeps the road/patch handoff atomic.
    for corner in junction_corners {
        let blend_width_at = |segment_id| {
            roads
                .get_segment(segment_id)
                .and_then(|segment| roads.get_profile(segment.profile_id))
                .map_or(0.0, |profile| profile.terrain_blend_width)
        };
        let blend_width_start = blend_width_at(corner.road_start_segment);
        let blend_width_end = blend_width_at(corner.road_end_segment);
        let v = |p: [f32; 3], lift: f32| Vector3::new(p[0], p[1] + ROAD_OFFSET_Y + lift, p[2]);
        let distance_xz =
            |a: [f32; 3], b: [f32; 3]| ((b[0] - a[0]).powi(2) + (b[2] - a[2]).powi(2)).sqrt();
        let sidewalk_total: f32 = corner
            .walk_inner
            .windows(2)
            .map(|pair| distance_xz(pair[0], pair[1]))
            .sum::<f32>()
            .max(0.001);
        // Anchor UV orientation and marching direction strictly to arm A.
        // Interpolating arm A's signed offset toward arm B's opposite-signed
        // offset collapses UV width through zero at the apex when both arms
        // share the same endpoint orientation relative to the junction node.
        let curb_width_sign = if corner.curb_start_outer_u >= corner.curb_start_inner_u {
            1.0
        } else {
            -1.0
        };
        let walk_width_sign = if corner.walk_start_outer_u >= corner.walk_start_inner_u {
            1.0
        } else {
            -1.0
        };
        let along_direction = -walk_width_sign;
        let mut curb_distance = 0.0f32;
        let mut sidewalk_distance = 0.0f32;
        const JOINT_SPACING: f32 = 1.5;
        const JOINT_HALF_WIDTH: f32 = 0.018;
        let mut next_sidewalk_joint =
            first_corner_joint_offset(corner.walk_start_v, along_direction, JOINT_SPACING);
        for i in 1..corner.road.len() {
            let (r0, r1) = (corner.road[i - 1], corner.road[i]);
            let (c0, c1) = (corner.curb_inner[i - 1], corner.curb_inner[i]);
            let (a0, a1) = (corner.walk_inner[i - 1], corner.walk_inner[i]);
            let (b0, b1) = (corner.walk_outer[i - 1], corner.walk_outer[i]);
            let curb_span = distance_xz(c0, c1);
            let curb_distance_prev = curb_distance;
            curb_distance += curb_span;
            let walk_span = distance_xz(a0, a1);
            let walk_distance_prev = sidewalk_distance;
            sidewalk_distance += walk_span;
            // Keep texture density in physical world metres with no diagonal shear
            // between curb foot and sidewalk top, and no sign-flip collapse at the apex.
            let curb_v0 = corner.curb_start_v + along_direction * curb_distance_prev;
            let curb_v1 = corner.curb_start_v + along_direction * curb_distance;
            let walk_v0 = corner.walk_start_v + along_direction * walk_distance_prev;
            let walk_v1 = corner.walk_start_v + along_direction * sidewalk_distance;
            let curb_w0 = distance_xz(c0, a0);
            let curb_w1 = distance_xz(c1, a1);
            let curb_inner_u0 = corner.curb_start_inner_u;
            let curb_outer_u0 = curb_inner_u0 + curb_width_sign * curb_w0;
            let curb_inner_u1 = corner.curb_start_inner_u;
            let curb_outer_u1 = curb_inner_u1 + curb_width_sign * curb_w1;
            let walk_w0 = distance_xz(a0, b0);
            let walk_w1 = distance_xz(a1, b1);
            let walk_inner_u0 = corner.walk_start_inner_u;
            let walk_outer_u0 = walk_inner_u0 + walk_width_sign * walk_w0;
            let walk_inner_u1 = corner.walk_start_inner_u;
            let walk_outer_u1 = walk_inner_u1 + walk_width_sign * walk_w1;
            // Asphalt owns the apron up to the curb's road-side foot;
            // it must not continue underneath the bevel or sidewalk.
            push_quad(
                &mut asphalt_positions,
                &mut asphalt_normals,
                &mut asphalt_uvs,
                &mut asphalt_indices,
                [v(r0, 0.002), v(r1, 0.002), v(c1, 0.0), v(c0, 0.0)],
            );
            // Use the same rounded cross-section as straight-road curbs.
            // The explicit curb-foot path matches each approach cross-section.
            let longitudinal_t0 = (i - 1) as f32 / (corner.road.len() - 1).max(1) as f32;
            let longitudinal_t1 = i as f32 / (corner.road.len() - 1).max(1) as f32;
            let curb_height0 = corner.curb_height
                + (corner.curb_height_end - corner.curb_height) * longitudinal_t0;
            let curb_height1 = corner.curb_height
                + (corner.curb_height_end - corner.curb_height) * longitudinal_t1;
            const PROFILE_STEPS: usize = 24;
            for step in 0..PROFILE_STEPS {
                let (x0, y0) = curb_profile_point(step as f32 / PROFILE_STEPS as f32);
                let (x1, y1) = curb_profile_point((step + 1) as f32 / PROFILE_STEPS as f32);
                let point = |base: [f32; 3], top: [f32; 3], x: f32| {
                    [
                        base[0] + (top[0] - base[0]) * x,
                        base[1],
                        base[2] + (top[2] - base[2]) * x,
                    ]
                };
                let p00 = point(c0, a0, x0);
                let p01 = point(c1, a1, x0);
                let p10 = point(c0, a0, x1);
                let p11 = point(c1, a1, x1);
                let p00v = v(p00, curb_height0 * y0);
                let p01v = v(p01, curb_height1 * y0);
                let p11v = v(p11, curb_height1 * y1);
                let p10v = v(p10, curb_height0 * y1);
                let profile_normal = |base: [f32; 3], top: [f32; 3], height: f32, t: f32| {
                    let lateral = Vector3::new(top[0] - base[0], 0.0, top[2] - base[2]);
                    curb_profile_normal(lateral, lateral.length(), height, t)
                };
                let t0 = step as f32 / PROFILE_STEPS as f32;
                let t1 = (step + 1) as f32 / PROFILE_STEPS as f32;
                let profile_u0 = curb_inner_u0 + (curb_outer_u0 - curb_inner_u0) * x0;
                let profile_u1 = curb_inner_u0 + (curb_outer_u0 - curb_inner_u0) * x1;
                let profile_u0_end = curb_inner_u1 + (curb_outer_u1 - curb_inner_u1) * x0;
                let profile_u1_end = curb_inner_u1 + (curb_outer_u1 - curb_inner_u1) * x1;
                push_quad_with_normals_uv(
                    &mut concrete_positions,
                    &mut concrete_normals,
                    &mut concrete_uvs,
                    &mut concrete_indices,
                    [p00v, p01v, p11v, p10v],
                    [
                        profile_normal(c0, a0, curb_height0, t0),
                        profile_normal(c1, a1, curb_height1, t0),
                        profile_normal(c1, a1, curb_height1, t1),
                        profile_normal(c0, a0, curb_height0, t1),
                    ],
                    [
                        Vector2::new(curb_v0, profile_u0),
                        Vector2::new(curb_v1, profile_u0_end),
                        Vector2::new(curb_v1, profile_u1_end),
                        Vector2::new(curb_v0, profile_u1),
                    ],
                );
            }
            push_quad_uv(
                &mut sidewalk_positions,
                &mut sidewalk_normals,
                &mut sidewalk_uvs,
                &mut sidewalk_indices,
                [
                    v(a0, curb_height0),
                    v(a1, curb_height1),
                    v(b1, curb_height1),
                    v(b0, curb_height0),
                ],
                [
                    Vector2::new(walk_inner_u0, walk_v0),
                    Vector2::new(walk_inner_u1, walk_v1),
                    Vector2::new(walk_outer_u1, walk_v1),
                    Vector2::new(walk_outer_u0, walk_v0),
                ],
            );

            let blend_width0 =
                blend_width_start + (blend_width_end - blend_width_start) * longitudinal_t0;
            let blend_width1 =
                blend_width_start + (blend_width_end - blend_width_start) * longitudinal_t1;
            let walk_width0 = distance_xz(a0, b0);
            let walk_width1 = distance_xz(a1, b1);
            if blend_width0.max(blend_width1) > 0.001 && walk_width0 > 0.001 && walk_width1 > 0.001
            {
                let extension = |inner: [f32; 3], outer: [f32; 3], width: f32| {
                    let length = distance_xz(inner, outer).max(0.001);
                    [
                        outer[0] + (outer[0] - inner[0]) / length * width,
                        outer[1],
                        outer[2] + (outer[2] - inner[2]) / length * width,
                    ]
                };
                let terrain0 = extension(a0, b0, blend_width0);
                let terrain1 = extension(a1, b1, blend_width1);
                let inner0 = v(b0, curb_height0);
                let inner1 = v(b1, curb_height1);
                let outer0 = Vector3::new(
                    terrain0[0],
                    terrain.height_at_mesh_surface(terrain0[0], terrain0[2]) + 0.012,
                    terrain0[2],
                );
                let outer1 = Vector3::new(
                    terrain1[0],
                    terrain.height_at_mesh_surface(terrain1[0], terrain1[2]) + 0.012,
                    terrain1[2],
                );
                push_quad(
                    &mut terrain_blend_positions,
                    &mut terrain_blend_normals,
                    &mut terrain_blend_uvs,
                    &mut terrain_blend_indices,
                    [inner0, inner1, outer1, outer0],
                );
            }

            // Continuous longitudinal placeholder joint at the curb/sidewalk boundary.
            let seam_outer = |a: [f32; 3], b: [f32; 3]| {
                [
                    a[0] + (b[0] - a[0]) * 0.025,
                    a[1],
                    a[2] + (b[2] - a[2]) * 0.025,
                ]
            };
            push_quad_uv(
                &mut sidewalk_positions,
                &mut sidewalk_normals,
                &mut sidewalk_uvs,
                &mut sidewalk_indices,
                [
                    v(a0, curb_height0 + 0.004),
                    v(a1, curb_height1 + 0.004),
                    v(seam_outer(a1, b1), curb_height1 + 0.004),
                    v(seam_outer(a0, b0), curb_height0 + 0.004),
                ],
                [
                    Vector2::new(walk_inner_u0, walk_v0),
                    Vector2::new(walk_inner_u1, walk_v1),
                    Vector2::new(walk_inner_u1 + walk_width_sign * walk_w1 * 0.025, walk_v1),
                    Vector2::new(walk_inner_u0 + walk_width_sign * walk_w0 * 0.025, walk_v0),
                ],
            );

            // Transverse joints use arc length anchored to arm A's 1.5 m slab grid
            // and have real longitudinal width (36 mm) matching straight-road joints.
            while sidewalk_distance + 1e-5 >= next_sidewalk_joint
                && next_sidewalk_joint < sidewalk_total - 0.02
            {
                let span = walk_span.max(1e-5);
                let t = ((next_sidewalk_joint - walk_distance_prev) / span).clamp(0.0, 1.0);
                let mix = |a: f32, b: f32| a + (b - a) * t;
                let inner = [mix(a0[0], a1[0]), mix(a0[1], a1[1]), mix(a0[2], a1[2])];
                let outer = [mix(b0[0], b1[0]), mix(b0[1], b1[1]), mix(b0[2], b1[2])];
                let h = mix(curb_height0, curb_height1) + 0.004;
                let inner_dir = {
                    let dx = a1[0] - a0[0];
                    let dz = a1[2] - a0[2];
                    let len = (dx * dx + dz * dz).sqrt().max(1e-5);
                    [dx / len, dz / len]
                };
                let outer_dir = {
                    let dx = b1[0] - b0[0];
                    let dz = b1[2] - b0[2];
                    let len = (dx * dx + dz * dz).sqrt();
                    if len > 1e-5 {
                        [dx / len, dz / len]
                    } else {
                        inner_dir
                    }
                };
                let shift =
                    |p: [f32; 3], d: [f32; 2], s: f32| [p[0] + d[0] * s, p[1], p[2] + d[1] * s];
                let joint_v0 = corner.walk_start_v
                    + along_direction * (next_sidewalk_joint - JOINT_HALF_WIDTH);
                let joint_v1 = corner.walk_start_v
                    + along_direction * (next_sidewalk_joint + JOINT_HALF_WIDTH);
                let joint_inner_u = mix(walk_inner_u0, walk_inner_u1);
                let joint_width = mix(walk_w0, walk_w1);
                push_quad_uv(
                    &mut sidewalk_positions,
                    &mut sidewalk_normals,
                    &mut sidewalk_uvs,
                    &mut sidewalk_indices,
                    [
                        v(shift(inner, inner_dir, -JOINT_HALF_WIDTH), h),
                        v(shift(inner, inner_dir, JOINT_HALF_WIDTH), h),
                        v(shift(outer, outer_dir, JOINT_HALF_WIDTH), h),
                        v(shift(outer, outer_dir, -JOINT_HALF_WIDTH), h),
                    ],
                    [
                        Vector2::new(joint_inner_u, joint_v0),
                        Vector2::new(joint_inner_u, joint_v1),
                        Vector2::new(joint_inner_u + walk_width_sign * joint_width, joint_v1),
                        Vector2::new(joint_inner_u + walk_width_sign * joint_width, joint_v0),
                    ],
                );
                next_sidewalk_joint += JOINT_SPACING;
            }
        }
    }
    for triangle in junction_triangles {
        let (positions, normals, uvs, indices) = if triangle.surface == "concrete" {
            (
                &mut concrete_positions,
                &mut concrete_normals,
                &mut concrete_uvs,
                &mut concrete_indices,
            )
        } else {
            (
                &mut asphalt_positions,
                &mut asphalt_normals,
                &mut asphalt_uvs,
                &mut asphalt_indices,
            )
        };
        let base = positions.len() as i32;
        let points = triangle.positions;
        let a = Vector3::new(points[0][0], points[0][1] + ROAD_OFFSET_Y, points[0][2]);
        let mut b = Vector3::new(points[1][0], points[1][1] + ROAD_OFFSET_Y, points[1][2]);
        let mut c = Vector3::new(points[2][0], points[2][1] + ROAD_OFFSET_Y, points[2][2]);
        // The XZ hull's winding is not a rendering contract. Normalize
        // every patch triangle to an upward-facing normal for Godot's
        // back-face culling and consistent tangent generation.
        let mut computed_normal = (b - a).cross(c - a);
        // Godot's ArrayMesh front-face convention is clockwise.
        // With the XZ projection used here, top-facing triangles have
        // a negative Y cross-product. Keep normals upward separately.
        if computed_normal.y > 0.0 {
            std::mem::swap(&mut b, &mut c);
            computed_normal = -computed_normal;
        }
        let normal = if computed_normal.length_squared() > 1e-8 {
            -computed_normal.normalized()
        } else {
            Vector3::new(0.0, 1.0, 0.0)
        };
        for point in [a, b, c] {
            positions.push(point);
            normals.push(normal);
            uvs.push(Vector2::new(point.x, point.z));
        }
        indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    let asphalt_tangents = generate_surface_tangents(
        &asphalt_positions,
        &asphalt_normals,
        &asphalt_uvs,
        &asphalt_indices,
    );
    let concrete_tangents = generate_surface_tangents(
        &concrete_positions,
        &concrete_normals,
        &concrete_uvs,
        &concrete_indices,
    );
    let sidewalk_tangents = generate_surface_tangents(
        &sidewalk_positions,
        &sidewalk_normals,
        &sidewalk_uvs,
        &sidewalk_indices,
    );
    let marking_tangents = generate_surface_tangents(
        &marking_positions,
        &marking_normals,
        &marking_uvs,
        &marking_indices,
    );
    let yellow_marking_tangents = generate_surface_tangents(
        &yellow_marking_positions,
        &yellow_marking_normals,
        &yellow_marking_uvs,
        &yellow_marking_indices,
    );
    RoadMeshData {
        asphalt_positions,
        asphalt_normals,
        asphalt_uvs,
        asphalt_indices,
        asphalt_tangents,
        concrete_positions,
        concrete_normals,
        concrete_uvs,
        concrete_indices,
        concrete_tangents,
        sidewalk_positions,
        sidewalk_normals,
        sidewalk_uvs,
        sidewalk_indices,
        sidewalk_tangents,
        terrain_blend_positions,
        terrain_blend_normals,
        terrain_blend_uvs,
        terrain_blend_indices,
        marking_positions,
        marking_normals,
        marking_uvs,
        marking_indices,
        marking_tangents,
        yellow_marking_positions,
        yellow_marking_normals,
        yellow_marking_uvs,
        yellow_marking_indices,
        yellow_marking_tangents,
        sidewalk_cap_positions,
        sidewalk_cap_normals,
        sidewalk_cap_uvs,
        sidewalk_cap_indices,
    }
}

const ROAD_RENDER_CHUNK_SIZE: f32 = 256.0;

fn road_chunk_key(pos: [f32; 2]) -> (i32, i32) {
    (
        (pos[0] / ROAD_RENDER_CHUNK_SIZE).floor() as i32,
        (pos[1] / ROAD_RENDER_CHUNK_SIZE).floor() as i32,
    )
}

fn hash_profile_input(
    profile: &RoadProfile,
    hasher: &mut std::collections::hash_map::DefaultHasher,
) {
    use std::hash::Hash;
    profile.id.hash(hasher);
    profile.width.to_bits().hash(hasher);
    profile.lanes.hash(hasher);
    profile.lane_count_on(0).hash(hasher);
    profile.lane_count_on(1).hash(hasher);
    profile.sidewalk_width_on(0).to_bits().hash(hasher);
    profile.sidewalk_width_on(1).to_bits().hash(hasher);
    profile.shoulder_width_on(0).to_bits().hash(hasher);
    profile.shoulder_width_on(1).to_bits().hash(hasher);
    profile.median_width.to_bits().hash(hasher);
    profile.curb_height.to_bits().hash(hasher);
    profile.curb_width.to_bits().hash(hasher);
    profile.terrain_blend_width.to_bits().hash(hasher);
    profile.terrain_offset.to_bits().hash(hasher);
    profile.surface.hash(hasher);
    profile.center_marking_style.hash(hasher);
    profile.center_marking_color.hash(hasher);
    profile.lane_marking_style.hash(hasher);
    profile.lane_marking_color.hash(hasher);
    profile.edge_marking_color.hash(hasher);
}

fn hash_segment_input(
    roads: &sim::Roads,
    segment_id: u32,
    hasher: &mut std::collections::hash_map::DefaultHasher,
) {
    use std::hash::Hash;
    let Some(segment) = roads.get_segment(segment_id) else {
        return;
    };
    segment.id.hash(hasher);
    segment.a.hash(hasher);
    segment.b.hash(hasher);
    segment.profile_id.hash(hasher);
    segment.length.to_bits().hash(hasher);
    match segment.elevation {
        sim::ElevationMode::Follow => 0u8.hash(hasher),
        sim::ElevationMode::Fixed { a, b } => {
            1u8.hash(hasher);
            a.to_bits().hash(hasher);
            b.to_bits().hash(hasher);
        }
    }
    match &segment.curve {
        None => 0u8.hash(hasher),
        Some(sim::CurveType::QuadraticBezier { ctrl }) => {
            1u8.hash(hasher);
            ctrl[0].to_bits().hash(hasher);
            ctrl[1].to_bits().hash(hasher);
        }
        Some(sim::CurveType::CubicBezier { ctrl_a, ctrl_b }) => {
            2u8.hash(hasher);
            for value in ctrl_a.iter().chain(ctrl_b.iter()) {
                value.to_bits().hash(hasher);
            }
        }
        Some(sim::CurveType::CircularArc { sweep_angle }) => {
            3u8.hash(hasher);
            sweep_angle.to_bits().hash(hasher);
        }
    }
    if let Some(node) = roads.get_node(segment.a) {
        node.pos[0].to_bits().hash(hasher);
        node.pos[1].to_bits().hash(hasher);
    }
    if let Some(node) = roads.get_node(segment.b) {
        node.pos[0].to_bits().hash(hasher);
        node.pos[1].to_bits().hash(hasher);
    }
    if let Some(profile) = roads.get_profile(segment.profile_id) {
        hash_profile_input(profile, hasher);
    }
}

fn hash_junction_input(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    node_id: u32,
    hasher: &mut std::collections::hash_map::DefaultHasher,
) {
    use std::hash::Hash;
    let Some(node) = roads.get_node(node_id) else {
        return;
    };
    let mut neighbors = roads.neighbors(node_id);
    neighbors.sort_by_key(|(_, segment_id)| *segment_id);
    neighbors.len().hash(hasher);
    if neighbors.len() < 2 {
        return;
    }
    node.id.hash(hasher);
    node.pos[0].to_bits().hash(hasher);
    node.pos[1].to_bits().hash(hasher);
    let mut radius = 8.0f32;
    let mut uses_terrain = false;
    for (_, segment_id) in neighbors {
        hash_segment_input(roads, segment_id, hasher);
        if let Some(segment) = roads.get_segment(segment_id) {
            uses_terrain |= matches!(segment.elevation, sim::ElevationMode::Follow);
            if let Some(profile) = roads.get_profile(segment.profile_id) {
                uses_terrain |= profile.terrain_blend_width > 0.0;
                radius = radius.max(
                    profile.width
                        + profile.sidewalk_width_on(0)
                        + profile.sidewalk_width_on(1)
                        + profile.shoulder_width_on(0)
                        + profile.shoulder_width_on(1)
                        + profile.terrain_blend_width,
                );
            }
        }
    }
    if uses_terrain {
        hash_terrain_region(
            terrain,
            [
                node.pos[0] - radius,
                node.pos[1] - radius,
                node.pos[0] + radius,
                node.pos[1] + radius,
            ],
            hasher,
        );
    }
}

fn hash_terrain_region(
    terrain: &sim::Terrain,
    bounds: [f32; 4],
    hasher: &mut std::collections::hash_map::DefaultHasher,
) {
    use std::hash::Hash;
    if bounds.iter().any(|value| !value.is_finite()) || !terrain.cell_size.is_finite() {
        return;
    }
    let extent = terrain.extent();
    let min_x = bounds[0].max(extent[0]);
    let min_y = bounds[1].max(extent[1]);
    let max_x = bounds[2].min(extent[2]);
    let max_y = bounds[3].min(extent[3]);
    if min_x > max_x || min_y > max_y {
        return;
    }
    let chunk_size = terrain.cell_size * sim::TERRAIN_CHUNK_CELLS as f32;
    if chunk_size <= 0.0 {
        return;
    }
    let first_x = ((min_x - terrain.origin[0]) / chunk_size).floor() as u32;
    let first_y = ((min_y - terrain.origin[1]) / chunk_size).floor() as u32;
    let last_x =
        (((max_x - terrain.origin[0]) / chunk_size).floor() as u32).min(terrain.chunks_x() - 1);
    let last_y =
        (((max_y - terrain.origin[1]) / chunk_size).floor() as u32).min(terrain.chunks_y() - 1);
    for cy in first_y..=last_y {
        for cx in first_x..=last_x {
            let index = (cy * terrain.chunks_x() + cx) as usize;
            (cx, cy, terrain.chunk_revision(index)).hash(hasher);
        }
    }
}

fn hash_segment_terrain(
    roads: &sim::Roads,
    terrain: &sim::Terrain,
    segment_id: u32,
    hasher: &mut std::collections::hash_map::DefaultHasher,
) {
    let Some(segment) = roads.get_segment(segment_id) else {
        return;
    };
    let Some(profile) = roads.get_profile(segment.profile_id) else {
        return;
    };
    if !matches!(segment.elevation, sim::ElevationMode::Follow)
        && profile.terrain_blend_width <= 0.0
    {
        return;
    }
    let radius = profile.width
        + profile.sidewalk_width_on(0)
        + profile.sidewalk_width_on(1)
        + profile.shoulder_width_on(0)
        + profile.shoulder_width_on(1)
        + profile.terrain_blend_width;
    let step = (terrain.cell_size * sim::TERRAIN_CHUNK_CELLS as f32 * 0.5).max(terrain.cell_size);
    let sample_count = (segment.length / step).ceil().max(1.0) as u32;
    for sample in 0..=sample_count {
        let distance = segment.length * sample as f32 / sample_count as f32;
        let center = roads.centerline_at(segment_id, distance).0;
        hash_terrain_region(
            terrain,
            [
                center[0] - radius,
                center[1] - radius,
                center[0] + radius,
                center[1] + radius,
            ],
            hasher,
        );
    }
}

fn road_chunk_signatures(roads: &sim::Roads, terrain: &sim::Terrain) -> HashMap<(i32, i32), u64> {
    use std::hash::Hasher;
    let mut hashers: HashMap<(i32, i32), std::collections::hash_map::DefaultHasher> =
        HashMap::new();
    for segment in &roads.segments {
        let midpoint = roads.centerline_at(segment.id, segment.length * 0.5).0;
        let hasher = hashers.entry(road_chunk_key(midpoint)).or_default();
        hash_segment_input(roads, segment.id, hasher);
        hash_segment_terrain(roads, terrain, segment.id, hasher);
        // Endpoint topology affects segment trimming. A newly attached or
        // removed approach must dirty the owning segment chunk as well as the
        // chunk that owns the junction patch.
        hash_junction_input(roads, terrain, segment.a, hasher);
        hash_junction_input(roads, terrain, segment.b, hasher);
    }
    for node in &roads.nodes {
        if roads.neighbors(node.id).len() < 2 {
            continue;
        }
        let hasher = hashers.entry(road_chunk_key(node.pos)).or_default();
        hash_junction_input(roads, terrain, node.id, hasher);
    }
    hashers
        .into_iter()
        .map(|(key, hasher)| (key, hasher.finish()))
        .collect()
}

#[cfg(test)]
mod road_chunk_invalidation_tests {
    use super::*;

    #[test]
    fn disconnected_road_changes_only_its_owned_chunk_signature() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([10.0, 10.0]);
        let b = roads.add_node([30.0, 10.0]);
        roads.add_segment(a, b, 0).unwrap();
        let terrain = sim::Terrain::default_world();
        let before = road_chunk_signatures(&roads, &terrain);
        let original_key = road_chunk_key(roads.centerline_at(0, 10.0).0);

        let c = roads.add_node([1200.0, 1200.0]);
        let d = roads.add_node([1240.0, 1200.0]);
        roads.add_segment(c, d, 0).unwrap();
        let after = road_chunk_signatures(&roads, &terrain);
        let distant_key = road_chunk_key(roads.centerline_at(1, 20.0).0);

        assert_eq!(before.get(&original_key), after.get(&original_key));
        assert!(after.contains_key(&distant_key));
        assert_ne!(original_key, distant_key);
    }

    #[test]
    fn terrain_edit_invalidates_only_roads_using_the_edited_region() {
        let mut roads = sim::Roads::default();
        let west_a = roads.add_node([-220.0, 0.0]);
        let west_b = roads.add_node([-180.0, 0.0]);
        let east_a = roads.add_node([100.0, 0.0]);
        let east_b = roads.add_node([140.0, 0.0]);
        roads.add_segment(west_a, west_b, 0).unwrap();
        roads.add_segment(east_a, east_b, 0).unwrap();
        let mut terrain = sim::Terrain::default_world();
        let before = road_chunk_signatures(&roads, &terrain);
        let west_key = road_chunk_key([-200.0, 0.0]);
        let east_key = road_chunk_key([120.0, 0.0]);

        terrain.set_raw(156, 256, 100);
        let after = road_chunk_signatures(&roads, &terrain);

        assert_ne!(before.get(&west_key), after.get(&west_key));
        assert_eq!(before.get(&east_key), after.get(&east_key));
    }

    #[test]
    fn terrain_edits_do_not_invalidate_fixed_roads_without_a_terrain_blend() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([-220.0, 0.0]);
        let b = roads.add_node([-180.0, 0.0]);
        roads.add_segment(a, b, 0).unwrap();
        roads.segments[0].elevation = sim::ElevationMode::Fixed { a: 0.0, b: 0.0 };
        let mut profile = roads.get_profile(0).unwrap().clone();
        profile.terrain_blend_width = 0.0;
        roads.update_profile(0, profile).unwrap();
        let mut terrain = sim::Terrain::default_world();
        let before = road_chunk_signatures(&roads, &terrain);

        terrain.set_raw(156, 256, 100);
        let after = road_chunk_signatures(&roads, &terrain);

        assert_eq!(before, after);
    }

    #[test]
    fn terrain_edits_invalidate_fixed_roads_with_a_terrain_blend() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([-220.0, 0.0]);
        let b = roads.add_node([-180.0, 0.0]);
        roads.add_segment(a, b, 0).unwrap();
        roads.segments[0].elevation = sim::ElevationMode::Fixed { a: 0.0, b: 0.0 };
        let mut terrain = sim::Terrain::default_world();
        let before = road_chunk_signatures(&roads, &terrain);

        terrain.set_raw(156, 256, 100);
        let after = road_chunk_signatures(&roads, &terrain);

        assert_ne!(before, after);
    }

    #[test]
    fn adding_a_junction_arm_invalidates_existing_approach_chunks() {
        let mut roads = sim::Roads::default();
        let center = roads.add_node([10.0, 10.0]);
        let west = roads.add_node([-990.0, 10.0]);
        let north = roads.add_node([10.0, 1010.0]);
        roads.add_segment(center, west, 0).unwrap();
        roads.add_segment(center, north, 0).unwrap();
        let terrain = sim::Terrain::default_world();
        let before = road_chunk_signatures(&roads, &terrain);
        let west_key = road_chunk_key(roads.centerline_at(0, 500.0).0);

        let east = roads.add_node([1010.0, 10.0]);
        roads.add_segment(center, east, 0).unwrap();
        let after = road_chunk_signatures(&roads, &terrain);

        assert_ne!(
            before.get(&west_key),
            after.get(&west_key),
            "an added junction arm changes the old approach's trim/return"
        );
        assert!(after.contains_key(&road_chunk_key(roads.get_node(center).unwrap().pos)));
    }
}

#[cfg(test)]
mod road_chunk_build_tests {
    use super::*;

    #[test]
    fn filtered_chunk_build_omits_disconnected_distant_roads() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([0.0, 0.0]);
        let b = roads.add_node([50.0, 0.0]);
        roads.add_segment(a, b, 0).unwrap();
        let c = roads.add_node([1200.0, 0.0]);
        let d = roads.add_node([1250.0, 0.0]);
        roads.add_segment(c, d, 0).unwrap();
        let terrain = sim::Terrain::default_world();

        let near = build_road_mesh_data(&roads, &terrain, Some((0, 0)));
        let far = build_road_mesh_data(&roads, &terrain, Some((4, 0)));
        assert!(!near.asphalt_positions.is_empty());
        assert!(!far.asphalt_positions.is_empty());
        assert!(near.asphalt_positions.iter().all(|p| p.x < 256.0));
        assert!(far.asphalt_positions.iter().all(|p| p.x >= 1024.0));
    }
}

fn road_mesh_data_to_dictionary(data: RoadMeshData) -> VarDictionary {
    let mut out = VarDictionary::new();
    out.set(
        "asphalt_positions",
        &PackedVector3Array::from(data.asphalt_positions.as_slice()),
    );
    out.set(
        "asphalt_normals",
        &PackedVector3Array::from(data.asphalt_normals.as_slice()),
    );
    out.set(
        "asphalt_uvs",
        &PackedVector2Array::from(data.asphalt_uvs.as_slice()),
    );
    out.set(
        "asphalt_indices",
        &PackedInt32Array::from(data.asphalt_indices.as_slice()),
    );
    out.set(
        "asphalt_tangents",
        &PackedFloat32Array::from(data.asphalt_tangents.as_slice()),
    );
    out.set(
        "concrete_positions",
        &PackedVector3Array::from(data.concrete_positions.as_slice()),
    );
    out.set(
        "concrete_normals",
        &PackedVector3Array::from(data.concrete_normals.as_slice()),
    );
    out.set(
        "concrete_uvs",
        &PackedVector2Array::from(data.concrete_uvs.as_slice()),
    );
    out.set(
        "concrete_indices",
        &PackedInt32Array::from(data.concrete_indices.as_slice()),
    );
    out.set(
        "concrete_tangents",
        &PackedFloat32Array::from(data.concrete_tangents.as_slice()),
    );
    out.set(
        "sidewalk_positions",
        &PackedVector3Array::from(data.sidewalk_positions.as_slice()),
    );
    out.set(
        "sidewalk_normals",
        &PackedVector3Array::from(data.sidewalk_normals.as_slice()),
    );
    out.set(
        "sidewalk_uvs",
        &PackedVector2Array::from(data.sidewalk_uvs.as_slice()),
    );
    out.set(
        "sidewalk_indices",
        &PackedInt32Array::from(data.sidewalk_indices.as_slice()),
    );
    out.set(
        "sidewalk_tangents",
        &PackedFloat32Array::from(data.sidewalk_tangents.as_slice()),
    );
    out.set(
        "terrain_blend_positions",
        &PackedVector3Array::from(data.terrain_blend_positions.as_slice()),
    );
    out.set(
        "terrain_blend_normals",
        &PackedVector3Array::from(data.terrain_blend_normals.as_slice()),
    );
    out.set(
        "terrain_blend_uvs",
        &PackedVector2Array::from(data.terrain_blend_uvs.as_slice()),
    );
    out.set(
        "terrain_blend_indices",
        &PackedInt32Array::from(data.terrain_blend_indices.as_slice()),
    );
    out.set(
        "marking_positions",
        &PackedVector3Array::from(data.marking_positions.as_slice()),
    );
    out.set(
        "marking_normals",
        &PackedVector3Array::from(data.marking_normals.as_slice()),
    );
    out.set(
        "marking_uvs",
        &PackedVector2Array::from(data.marking_uvs.as_slice()),
    );
    out.set(
        "marking_indices",
        &PackedInt32Array::from(data.marking_indices.as_slice()),
    );
    out.set(
        "marking_tangents",
        &PackedFloat32Array::from(data.marking_tangents.as_slice()),
    );
    out.set(
        "yellow_marking_positions",
        &PackedVector3Array::from(data.yellow_marking_positions.as_slice()),
    );
    out.set(
        "yellow_marking_normals",
        &PackedVector3Array::from(data.yellow_marking_normals.as_slice()),
    );
    out.set(
        "yellow_marking_uvs",
        &PackedVector2Array::from(data.yellow_marking_uvs.as_slice()),
    );
    out.set(
        "yellow_marking_indices",
        &PackedInt32Array::from(data.yellow_marking_indices.as_slice()),
    );
    out.set(
        "yellow_marking_tangents",
        &PackedFloat32Array::from(data.yellow_marking_tangents.as_slice()),
    );
    out.set(
        "sidewalk_cap_positions",
        &PackedVector3Array::from(data.sidewalk_cap_positions.as_slice()),
    );
    out.set(
        "sidewalk_cap_normals",
        &PackedVector3Array::from(data.sidewalk_cap_normals.as_slice()),
    );
    out.set(
        "sidewalk_cap_uvs",
        &PackedVector2Array::from(data.sidewalk_cap_uvs.as_slice()),
    );
    out.set(
        "sidewalk_cap_indices",
        &PackedInt32Array::from(data.sidewalk_cap_indices.as_slice()),
    );
    out
}

fn run_road_mesh_worker(
    requests: std::sync::mpsc::Receiver<RoadMeshJob>,
    results: std::sync::mpsc::SyncSender<RoadMeshResult>,
) {
    use std::sync::mpsc::TryRecvError;
    while let Ok(mut job) = requests.recv() {
        // Coalesce queued edits. The worker spends time only on the newest
        // complete graph snapshot available before generation starts.
        loop {
            match requests.try_recv() {
                Ok(newest) => job = newest,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        let started = std::time::Instant::now();
        let signatures = road_chunk_signatures(&job.roads, &job.terrain);
        let mut removed: Vec<(i32, i32)> = job
            .known_signatures
            .keys()
            .filter(|key| !signatures.contains_key(key))
            .copied()
            .collect();
        removed.sort_unstable();
        let mut changed_keys: Vec<(i32, i32)> = signatures
            .iter()
            .filter_map(|(key, signature)| {
                (job.known_signatures.get(key) != Some(signature)).then_some(*key)
            })
            .collect();
        changed_keys.sort_unstable();
        let chunks = changed_keys
            .into_iter()
            .map(|(x, z)| RoadMeshChunk {
                x,
                z,
                signature: signatures[&(x, z)],
                data: build_road_mesh_data(&job.roads, &job.terrain, Some((x, z))),
            })
            .collect();
        let result = RoadMeshResult {
            revision: job.revision,
            duration_ms: started.elapsed().as_secs_f64() * 1000.0,
            chunks,
            removed,
        };
        if results.send(result).is_err() {
            return;
        }
    }
}

struct BridgeExtension;

#[gdextension]
unsafe impl ExtensionLibrary for BridgeExtension {}

#[derive(GodotClass)]
#[class(base = Node)]
struct CityBridge {
    sim: Option<Sim>,
    accumulator: f64,
    paused: bool,
    speed: f64,
    loaded_path: Option<String>,
    sunfield_request_tx: std::sync::mpsc::Sender<SunFieldJob>,
    sunfield_result_rx: std::sync::mpsc::Receiver<SunFieldResult>,
    sunfield_debug_casters: Vec<[f32; 8]>,
    sunfield_road_points: Vec<[f32; 3]>,
    sunfield_caster_revision: u32,
    road_mesh_request_tx: std::sync::mpsc::SyncSender<RoadMeshJob>,
    road_mesh_result_rx: std::sync::mpsc::Receiver<RoadMeshResult>,
    road_mesh_requested_revision: u64,
    road_mesh_revision_serial: std::cell::Cell<u64>,
    road_mesh_seen_roads_revision: std::cell::Cell<u32>,
    road_mesh_seen_terrain_revision: std::cell::Cell<u32>,
    terrain_stroke_id: Option<i64>,
    road_mesh_chunk_signatures: HashMap<(i32, i32), u64>,
    road_mesh_pending_result: Option<RoadMeshResult>,
    base: Base<Node>,
}

#[godot_api]
impl INode for CityBridge {
    fn init(base: Base<Node>) -> Self {
        let (road_mesh_request_tx, road_mesh_request_rx) =
            std::sync::mpsc::sync_channel::<RoadMeshJob>(1);
        let (road_mesh_result_tx, road_mesh_result_rx) =
            std::sync::mpsc::sync_channel::<RoadMeshResult>(1);
        std::thread::Builder::new()
            .name("road-mesh-worker".into())
            .spawn(move || run_road_mesh_worker(road_mesh_request_rx, road_mesh_result_tx))
            .expect("failed to start road mesh worker");
        let (request_tx, request_rx) = std::sync::mpsc::channel::<SunFieldJob>();
        let (result_tx, result_rx) = std::sync::mpsc::channel::<SunFieldResult>();
        // Legacy SunField worker intentionally not started. Keep its worker,
        // channels, and request API in source for a future deliberate reactivation.
        // Dropping the unused endpoints makes legacy requests fail closed.
        drop(request_rx);
        drop(result_tx);
        Self {
            sim: None,
            accumulator: 0.0,
            paused: false,
            speed: 1.0,
            loaded_path: None,
            sunfield_request_tx: request_tx,
            sunfield_result_rx: result_rx,
            sunfield_debug_casters: Vec::new(),
            sunfield_road_points: Vec::new(),
            sunfield_caster_revision: 0,
            road_mesh_request_tx,
            road_mesh_result_rx,
            road_mesh_requested_revision: u64::MAX,
            road_mesh_revision_serial: std::cell::Cell::new(0),
            road_mesh_seen_roads_revision: std::cell::Cell::new(u32::MAX),
            road_mesh_seen_terrain_revision: std::cell::Cell::new(u32::MAX),
            terrain_stroke_id: None,
            road_mesh_chunk_signatures: HashMap::new(),
            road_mesh_pending_result: None,
            base,
        }
    }
}

#[godot_api]
impl CityBridge {
    #[func]
    fn drain_profile_samples(&self) -> Array<VarDictionary> {
        let mut out = Array::<VarDictionary>::new();
        for sample in sim::drain_profile_samples() {
            let mut item = VarDictionary::new();
            item.set("name", sample.name);
            item.set("calls", sample.calls as i64);
            item.set("total_ms", sample.total_ns as f64 / 1_000_000.0);
            item.set(
                "average_ms",
                sample.total_ns as f64 / sample.calls.max(1) as f64 / 1_000_000.0,
            );
            item.set("max_ms", sample.max_ns as f64 / 1_000_000.0);
            out.push(&item);
        }
        out
    }

    #[func]
    fn init_world(&mut self, save_path: GString) {
        let path = save_path.to_string();
        match Sim::load(&path) {
            Ok(s) => {
                godot_print!("bridge: loaded {} civs from {}", s.civs(), path);
                self.sim = Some(s);
                self.road_mesh_requested_revision = u64::MAX;
                self.road_mesh_seen_roads_revision.set(u32::MAX);
                self.road_mesh_seen_terrain_revision.set(u32::MAX);
                self.road_mesh_chunk_signatures.clear();
                self.road_mesh_pending_result = None;
                self.loaded_path = Some(path);
            }
            Err(e) => godot_error!("bridge: load failed: {}", e),
        }
    }

    #[func]
    fn tick(&mut self, delta: f64) -> bool {
        let _profile_scope = sim::ProfileScope::new("RustBridge/tick");
        if self.paused {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };

        self.accumulator += delta * self.speed;

        let tick_len = 1.0 / sim::TICKS_PER_SECOND;
        let budget = std::time::Duration::from_millis(8);
        let start = std::time::Instant::now();
        let mut ticked = false;
        while self.accumulator >= tick_len {
            sim.tick();
            self.accumulator -= tick_len;
            ticked = true;
            if start.elapsed() >= budget {
                break;
            }
        }
        // Still far behind after spending the budget: drop the backlog instead of spiralling.
        if self.accumulator > tick_len * 10.0 {
            self.accumulator = 0.0;
        }
        ticked
    }

    #[func]
    fn set_paused(&mut self, paused: bool) {
        self.paused = paused;
        if !paused {
            self.accumulator = 0.0;
        }
    }

    #[func]
    fn set_speed(&mut self, speed: f64) {
        self.speed = speed.clamp(0.1, 20.0);
    }

    #[func]
    fn is_paused(&self) -> bool {
        self.paused
    }

    #[func]
    fn get_speed(&self) -> f64 {
        self.speed
    }

    #[func]
    fn get_render_buffer(&self) -> PackedFloat32Array {
        let _profile_scope = sim::ProfileScope::new("RustBridge/get_render_buffer");
        let Some(s) = &self.sim else {
            return PackedFloat32Array::new();
        };
        let n = s.civs() as usize;
        let mut buf = Vec::with_capacity(n * 12);
        for i in 0..n {
            let pos = s.civ_pos_at(i);
            let oy = s.terrain.height_at(pos[0], pos[1]) + 0.5;
            buf.extend_from_slice(&[
                1.0, 0.0, 0.0, pos[0], 0.0, 1.0, 0.0, oy, 0.0, 0.0, 1.0, pos[1],
            ]);
        }
        PackedFloat32Array::from(buf.as_slice())
    }

    #[func]
    fn get_sites_buffer(&self) -> PackedFloat32Array {
        let _profile_scope = sim::ProfileScope::new("RustBridge/get_sites_buffer");
        let Some(s) = &self.sim else {
            return PackedFloat32Array::new();
        };
        let n = s.site_count() as usize;
        // 13 floats per site: 12 transform + 1 kind
        let mut buf = Vec::with_capacity(n * 13);
        for i in 0..n {
            let site = s.site(i);
            let x = site.pos[0];
            let z = site.pos[1];
            buf.extend_from_slice(&[
                1.0,
                0.0,
                0.0,
                x,
                0.0,
                1.0,
                0.0,
                3.0,
                0.0,
                0.0,
                1.0,
                z,
                site.kind as f32,
            ]);
        }
        PackedFloat32Array::from(buf.as_slice())
    }
    #[func]
    fn get_site_count(&self) -> u32 {
        self.sim.as_ref().map(|s| s.site_count()).unwrap_or(0)
    }
    #[func]
    fn get_terrain_revision(&self) -> u32 {
        self.sim.as_ref().map(|s| s.terrain.revision).unwrap_or(0)
    }

    /// Replace session-only debug occluders. Records are center_x, center_z,
    /// half_width, half_depth, top_y, center_y, shape (0=box, 1=ellipsoid), and vertical radius.
    #[func]
    fn set_sunfield_debug_casters(&mut self, records: PackedFloat32Array) {
        self.sunfield_debug_casters.clear();
        for record in records.as_slice().chunks_exact(8) {
            if record.iter().all(|value| value.is_finite()) && record[2] > 0.0 && record[3] > 0.0 {
                self.sunfield_debug_casters.push([
                    record[0], record[1], record[2], record[3], record[4], record[5], record[6],
                    record[7],
                ]);
            }
        }
        self.sunfield_caster_revision = self.sunfield_caster_revision.wrapping_add(1);
    }

    /// Replace sampled road-surface points as x/y/z triples. Road geometry is
    /// already tessellated by the renderer, so these samples follow its actual grade.
    #[func]
    fn set_sunfield_road_points(&mut self, points: PackedFloat32Array) {
        self.sunfield_road_points.clear();
        for point in points.as_slice().chunks_exact(3) {
            if point.iter().all(|value| value.is_finite()) {
                self.sunfield_road_points
                    .push([point[0], point[1], point[2]]);
            }
        }
        self.sunfield_caster_revision = self.sunfield_caster_revision.wrapping_add(1);
    }

    #[func]
    fn get_sunfield_caster_revision(&self) -> u32 {
        self.sunfield_caster_revision
    }

    /// Snapshot authoritative terrain/building inputs on the main thread and
    /// queue the CPU sweep. The worker receives owned plain Rust data only.
    #[func]
    fn request_sun_field(
        &self,
        request_id: i64,
        sun_x: f32,
        sun_z: f32,
        sun_elevation: f32,
    ) -> bool {
        let Some(s) = &self.sim else {
            return false;
        };
        let terrain = &s.terrain;
        // Keep the shadow sampling grid independent from terrain-mesh resolution.
        // 1m is the initial quality/performance target; compare 0.5m in the
        // calibration scene before lowering the production value.
        const SUNFIELD_CELL_SIZE: f32 = 1.0;
        let world_width = (terrain.cols.saturating_sub(1) as f32) * terrain.cell_size;
        let world_depth = (terrain.rows.saturating_sub(1) as f32) * terrain.cell_size;
        let width = (world_width / SUNFIELD_CELL_SIZE).ceil() as usize + 1;
        let height = (world_depth / SUNFIELD_CELL_SIZE).ceil() as usize + 1;
        // The dense shadow grid cannot cover a large map.
        if width.saturating_mul(height) > 4_200_000 {
            return false;
        }
        let cell_size = SUNFIELD_CELL_SIZE;
        let origin = terrain.origin;
        let mut heights = Vec::with_capacity(width.saturating_mul(height));
        for z in 0..height {
            let world_z = origin[1] + z as f32 * cell_size;
            for x in 0..width {
                let world_x = origin[0] + x as f32 * cell_size;
                heights.push(terrain.height_at_mesh_surface(world_x, world_z));
            }
        }

        // Stamp site footprints by testing cell centers against the actual
        // footprint. This avoids floor/ceil expansion at every edge.
        for site in &s.sites {
            let top = terrain.height_at_mesh_surface(site.pos[0], site.pos[1]) + 6.0;
            let min_x = (((site.pos[0] - 1.5 - origin[0]) / cell_size).floor() as i32).max(0);
            let max_x =
                (((site.pos[0] + 1.5 - origin[0]) / cell_size).ceil() as i32).min(width as i32 - 1);
            let min_z = (((site.pos[1] - 1.5 - origin[1]) / cell_size).floor() as i32).max(0);
            let max_z = (((site.pos[1] + 1.5 - origin[1]) / cell_size).ceil() as i32)
                .min(height as i32 - 1);
            for z in min_z..=max_z {
                for x in min_x..=max_x {
                    let world_x = origin[0] + x as f32 * cell_size;
                    let world_z = origin[1] + z as f32 * cell_size;
                    if (world_x - site.pos[0]).abs() <= 1.5 && (world_z - site.pos[1]).abs() <= 1.5
                    {
                        let index = z as usize * width + x as usize;
                        heights[index] = heights[index].max(top);
                    }
                }
            }
        }

        // Shape-aware debug casters use the same cell-center convention.
        // Spheres contribute their actual upper hemisphere, not a square AABB.
        for caster in &self.sunfield_debug_casters {
            let [cx, cz, half_x, half_z, top, center_y, shape, half_y] = *caster;
            let min_x = (((cx - half_x - origin[0]) / cell_size).floor() as i32).max(0);
            let max_x =
                (((cx + half_x - origin[0]) / cell_size).ceil() as i32).min(width as i32 - 1);
            let min_z = (((cz - half_z - origin[1]) / cell_size).floor() as i32).max(0);
            let max_z =
                (((cz + half_z - origin[1]) / cell_size).ceil() as i32).min(height as i32 - 1);
            for z in min_z..=max_z {
                for x in min_x..=max_x {
                    let world_x = origin[0] + x as f32 * cell_size;
                    let world_z = origin[1] + z as f32 * cell_size;
                    let dx = world_x - cx;
                    let dz = world_z - cz;
                    let sample_height = if shape >= 0.5 {
                        let nx = dx / half_x.max(0.001);
                        let nz = dz / half_z.max(0.001);
                        let radial_sq = nx * nx + nz * nz;
                        if radial_sq > 1.0 {
                            continue;
                        }
                        center_y + half_y * (1.0 - radial_sq).max(0.0).sqrt()
                    } else {
                        if dx.abs() > half_x || dz.abs() > half_z {
                            continue;
                        }
                        top
                    };
                    let index = z as usize * width + x as usize;
                    heights[index] = heights[index].max(sample_height);
                }
            }
        }

        // Road samples are mapped to the nearest high-resolution cell.
        for point in &self.sunfield_road_points {
            let x = ((point[0] - origin[0]) / cell_size).round() as i32;
            let z = ((point[2] - origin[1]) / cell_size).round() as i32;
            if x >= 0 && z >= 0 && x < width as i32 && z < height as i32 {
                let index = z as usize * width + x as usize;
                heights[index] = heights[index].max(point[1]);
            }
        }
        let job = SunFieldJob {
            request_id,
            width,
            height,
            cell_size,
            origin,
            heights,
            sun_direction: [sun_x, sun_z],
            sun_elevation,
            terrain_revision: terrain.revision,
            site_count: s.site_count(),
            caster_revision: self.sunfield_caster_revision,
        };
        self.sunfield_request_tx.send(job).is_ok()
    }

    /// Return the newest completed worker result. Godot calls this on its
    /// main thread and performs texture creation/upload there.
    #[func]
    fn poll_sun_field(&self) -> VarDictionary {
        let mut newest: Option<SunFieldResult> = None;
        while let Ok(result) = self.sunfield_result_rx.try_recv() {
            newest = Some(result);
        }
        let Some(result) = newest else {
            return VarDictionary::new();
        };
        let mut out = VarDictionary::new();
        out.set("request_id", result.request_id);
        out.set("width", result.width as i32);
        out.set("height", result.height as i32);
        out.set("cell_size", result.cell_size);
        out.set("origin_x", result.origin[0]);
        out.set("origin_z", result.origin[1]);
        out.set("terrain_revision", result.terrain_revision as i64);
        out.set("site_count", result.site_count as i64);
        out.set("caster_revision", result.caster_revision as i64);
        out.set("shadowed_cells", result.shadowed_cells as i64);
        out.set("max_shadow_depth", result.max_shadow_depth);
        out.set("error", result.error.unwrap_or_default());
        out.set(
            "shadow_depths",
            &PackedFloat32Array::from(result.shadow_depths.as_slice()),
        );
        out
    }

    #[func]
    fn get_roads_revision(&self) -> u32 {
        self.sim.as_ref().map(|s| s.roads.revision).unwrap_or(0)
    }
    fn current_road_mesh_revision(&self) -> u64 {
        if let Some(sim) = self.sim.as_ref() {
            let roads_revision = sim.roads.geometry_revision;
            let terrain_revision = sim.terrain.revision;
            if self.road_mesh_seen_roads_revision.get() != roads_revision
                || (self.terrain_stroke_id.is_none()
                    && self.road_mesh_seen_terrain_revision.get() != terrain_revision)
            {
                self.road_mesh_revision_serial
                    .set(self.road_mesh_revision_serial.get().wrapping_add(1));
                self.road_mesh_seen_roads_revision.set(roads_revision);
                if self.terrain_stroke_id.is_none() {
                    self.road_mesh_seen_terrain_revision.set(terrain_revision);
                }
            }
        }
        self.road_mesh_revision_serial.get()
    }

    #[func]
    fn get_road_geometry_revision(&self) -> i64 {
        self.current_road_mesh_revision() as i64
    }
    #[func]
    fn request_road_mesh_buffer(&mut self) {
        let _snapshot_scope = sim::ProfileScope::new("RustBridge/request_road_mesh_snapshot");
        let Some(sim) = self.sim.as_ref() else {
            return;
        };
        let revision = self.current_road_mesh_revision();
        if revision == self.road_mesh_requested_revision {
            return;
        }
        let job = RoadMeshJob {
            revision,
            roads: sim.roads.clone(),
            terrain: sim.terrain.clone(),
            known_signatures: self.road_mesh_chunk_signatures.clone(),
        };
        match self.road_mesh_request_tx.try_send(job) {
            Ok(()) => self.road_mesh_requested_revision = revision,
            Err(std::sync::mpsc::TrySendError::Full(_)) => {}
            Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                godot_warn!("road mesh worker disconnected");
            }
        }
    }

    #[func]
    fn poll_road_mesh_buffer(&mut self) -> VarDictionary {
        let current_revision = if self.sim.is_some() {
            self.current_road_mesh_revision()
        } else {
            u64::MAX
        };
        if self
            .road_mesh_pending_result
            .as_ref()
            .is_some_and(|result| result.revision != current_revision)
        {
            self.road_mesh_pending_result = None;
        }
        if self.road_mesh_pending_result.is_none() {
            while let Ok(result) = self.road_mesh_result_rx.try_recv() {
                if result.revision == current_revision {
                    self.road_mesh_pending_result = Some(result);
                }
            }
        }
        let Some(mut result) = self.road_mesh_pending_result.take() else {
            return VarDictionary::new();
        };
        if result.revision != current_revision {
            return VarDictionary::new();
        }

        // Limit packed-array conversion on the main thread as well as the
        // subsequent MeshInstance upload. Large edits are streamed over frames.
        let mut budget = 2usize;
        let mut changed_chunks = Array::<VarDictionary>::new();
        let mut removed_chunks = Array::<VarDictionary>::new();
        while budget > 0 {
            if let Some(chunk) = result.chunks.pop() {
                let mut item = road_mesh_data_to_dictionary(chunk.data);
                item.set("chunk_x", chunk.x);
                item.set("chunk_z", chunk.z);
                item.set("chunk_signature", chunk.signature as i64);
                changed_chunks.push(&item);
                budget -= 1;
            } else if let Some((x, z)) = result.removed.pop() {
                let mut item = VarDictionary::new();
                item.set("chunk_x", x);
                item.set("chunk_z", z);
                removed_chunks.push(&item);
                budget -= 1;
            } else {
                break;
            }
        }
        let revision = result.revision;
        let duration_ms = result.duration_ms;
        if !result.chunks.is_empty() || !result.removed.is_empty() {
            self.road_mesh_pending_result = Some(result);
        }
        let mut out = VarDictionary::new();
        out.set("revision", revision as i64);
        out.set("worker_ms", duration_ms);
        out.set("chunks", &changed_chunks);
        out.set("removed_chunks", &removed_chunks);
        out
    }

    #[func]
    fn acknowledge_road_mesh_chunk(
        &mut self,
        revision: i64,
        chunk_x: i32,
        chunk_z: i32,
        signature: i64,
    ) {
        let current = if self.sim.is_some() {
            self.current_road_mesh_revision() as i64
        } else {
            0
        };
        if current != revision {
            return;
        }
        self.road_mesh_chunk_signatures
            .insert((chunk_x, chunk_z), signature as u64);
    }

    #[func]
    fn acknowledge_road_mesh_chunk_removed(&mut self, revision: i64, chunk_x: i32, chunk_z: i32) {
        let current = if self.sim.is_some() {
            self.current_road_mesh_revision() as i64
        } else {
            0
        };
        if current != revision {
            return;
        }
        self.road_mesh_chunk_signatures.remove(&(chunk_x, chunk_z));
    }

    #[func]
    fn add_road_node(&mut self, x: f32, y: f32) -> i32 {
        let Some(sim) = self.sim.as_mut() else {
            return -1;
        };
        sim.add_road_node([x, y]) as i32
    }
    /// Preview proposed auto-intersections without changing the graph.
    /// The same Roads intersection query is used when the segment is committed.
    #[func]
    fn preview_road_intersections(
        &self,
        start_node: i32,
        end_x: f32,
        end_y: f32,
        curve_kind: i32,
        ctrl_a_x: f32,
        ctrl_a_y: f32,
        ctrl_b_x: f32,
        ctrl_b_y: f32,
    ) -> PackedVector2Array {
        if start_node < 0 {
            return PackedVector2Array::new();
        }
        let Some(sim) = &self.sim else {
            return PackedVector2Array::new();
        };
        let curve = match curve_kind {
            1 => Some(CurveType::CubicBezier {
                ctrl_a: [ctrl_a_x, ctrl_a_y],
                ctrl_b: [ctrl_b_x, ctrl_b_y],
            }),
            2 => Some(CurveType::QuadraticBezier {
                ctrl: [ctrl_a_x, ctrl_a_y],
            }),
            3 => {
                let Some(start) = sim.roads.get_node(start_node as u32) else {
                    return PackedVector2Array::new();
                };
                let Some(curve) =
                    sim::Roads::circular_arc_curve(start.pos, [end_x, end_y], [ctrl_a_x, ctrl_a_y])
                else {
                    return PackedVector2Array::new();
                };
                Some(curve)
            }
            _ => None,
        };
        let points =
            sim.roads
                .preview_segment_intersections(start_node as u32, [end_x, end_y], curve);
        let converted: Vec<Vector2> = points.iter().map(|p| Vector2::new(p[0], p[1])).collect();
        PackedVector2Array::from(converted.as_slice())
    }

    #[func]
    fn add_road_segment(
        &mut self,
        a: i32,
        b: i32,
        auto_intersect: bool,
        profile_id: i32,
    ) -> VarDictionary {
        if a < 0 || b < 0 || profile_id < 0 {
            return VarDictionary::new();
        }
        let Some(sim) = self.sim.as_mut() else {
            return VarDictionary::new();
        };
        let result = if auto_intersect {
            sim.add_road_segment_auto(a as u32, b as u32, profile_id as u32)
        } else {
            sim.add_road_segment(a as u32, b as u32, profile_id as u32)
                .map(|id| vec![id])
        };
        match result {
            Ok(ids) => {
                let mut out = VarDictionary::new();
                out.set("count", ids.len() as i32);
                out.set("last_id", *ids.last().unwrap_or(&0) as i32);
                out
            }
            Err(e) => {
                godot_warn!("add_road_segment failed: {}", e);
                VarDictionary::new()
            }
        }
    }

    #[func]
    fn add_road_segment_curved(
        &mut self,
        a: i32,
        b: i32,
        ctrl_a_x: f32,
        ctrl_a_y: f32,
        ctrl_b_x: f32,
        ctrl_b_y: f32,
        auto_intersect: bool,
        profile_id: i32,
    ) -> VarDictionary {
        if a < 0 || b < 0 || profile_id < 0 {
            return VarDictionary::new();
        }
        let Some(sim) = self.sim.as_mut() else {
            return VarDictionary::new();
        };
        let result = if auto_intersect {
            sim.add_road_segment_curved_auto(
                a as u32,
                b as u32,
                profile_id as u32,
                [ctrl_a_x, ctrl_a_y],
                [ctrl_b_x, ctrl_b_y],
            )
        } else {
            sim.add_road_segment_curved(
                a as u32,
                b as u32,
                profile_id as u32,
                [ctrl_a_x, ctrl_a_y],
                [ctrl_b_x, ctrl_b_y],
            )
            .map(|id| vec![id])
        };
        match result {
            Ok(ids) => {
                let mut out = VarDictionary::new();
                out.set("count", ids.len() as i32);
                out.set("last_id", *ids.last().unwrap_or(&0) as i32);
                out
            }
            Err(e) => {
                godot_warn!("add_road_segment_curved failed: {}", e);
                VarDictionary::new()
            }
        }
    }

    #[func]
    fn add_road_segment_quadratic(
        &mut self,
        a: i32,
        b: i32,
        ctrl_x: f32,
        ctrl_y: f32,
        auto_intersect: bool,
        profile_id: i32,
    ) -> VarDictionary {
        if a < 0 || b < 0 || profile_id < 0 {
            return VarDictionary::new();
        }
        let Some(sim) = self.sim.as_mut() else {
            return VarDictionary::new();
        };
        let result = if auto_intersect {
            sim.add_road_segment_quadratic_auto(
                a as u32,
                b as u32,
                profile_id as u32,
                [ctrl_x, ctrl_y],
            )
        } else {
            sim.add_road_segment_quadratic(a as u32, b as u32, profile_id as u32, [ctrl_x, ctrl_y])
                .map(|id| vec![id])
        };
        match result {
            Ok(ids) => {
                let mut out = VarDictionary::new();
                out.set("count", ids.len() as i32);
                out.set("last_id", *ids.last().unwrap_or(&0) as i32);
                out
            }
            Err(e) => {
                godot_warn!("add_road_segment_quadratic failed: {}", e);
                VarDictionary::new()
            }
        }
    }

    #[func]
    fn add_road_segment_arc(
        &mut self,
        a: i32,
        b: i32,
        through_x: f32,
        through_y: f32,
        auto_intersect: bool,
        profile_id: i32,
    ) -> VarDictionary {
        if a < 0 || b < 0 || profile_id < 0 {
            return VarDictionary::new();
        }
        let Some(sim) = self.sim.as_mut() else {
            return VarDictionary::new();
        };
        let through = [through_x, through_y];
        let result = if auto_intersect {
            sim.add_road_segment_arc_auto(a as u32, b as u32, profile_id as u32, through)
        } else {
            sim.add_road_segment_arc(a as u32, b as u32, profile_id as u32, through)
                .map(|id| vec![id])
        };
        match result {
            Ok(ids) => {
                let mut out = VarDictionary::new();
                out.set("count", ids.len() as i32);
                out.set("last_id", *ids.last().unwrap_or(&0) as i32);
                out
            }
            Err(error) => {
                godot_warn!("add_road_segment_arc failed: {}", error);
                VarDictionary::new()
            }
        }
    }

    #[func]
    fn sample_circular_arc(
        &self,
        start_x: f32,
        start_y: f32,
        end_x: f32,
        end_y: f32,
        through_x: f32,
        through_y: f32,
    ) -> PackedVector2Array {
        let Some(points) = sim::Roads::sample_circular_arc(
            [start_x, start_y],
            [end_x, end_y],
            [through_x, through_y],
            32,
        ) else {
            return PackedVector2Array::new();
        };
        let converted: Vec<Vector2> = points
            .into_iter()
            .map(|point| Vector2::new(point[0], point[1]))
            .collect();
        PackedVector2Array::from(converted.as_slice())
    }

    /// 4 floats per intersection node: x, y, id, degree. Only includes nodes with
    /// degree >= 3 (T-junctions and crosses). Used by road_nodes.gd for the
    /// placeholder visualization.
    #[func]
    fn get_intersection_nodes_buffer(&self) -> PackedFloat32Array {
        let Some(sim) = &self.sim else {
            return PackedFloat32Array::new();
        };
        let mut buf = Vec::new();
        for node in &sim.roads.nodes {
            let degree = sim.roads.neighbors(node.id).len();
            if degree >= 3 {
                buf.extend_from_slice(&[node.pos[0], node.pos[1], node.id as f32, degree as f32]);
            }
        }
        PackedFloat32Array::from(buf.as_slice())
    }

    #[func]
    fn snap_curve_endpoint(&self, node_id: i32, ctrl_x: f32, ctrl_y: f32) -> Vector2 {
        if node_id < 0 {
            return Vector2::new(ctrl_x, ctrl_y);
        }
        let Some(sim) = &self.sim else {
            return Vector2::new(ctrl_x, ctrl_y);
        };
        let snapped = sim
            .roads
            .snap_curve_endpoint(node_id as u32, [ctrl_x, ctrl_y]);
        Vector2::new(snapped[0], snapped[1])
    }

    #[func]
    fn quadratic_control_aligned_to_roads(
        &self,
        start_node: i32,
        end_node: i32,
        cursor_x: f32,
        cursor_y: f32,
    ) -> Vector2 {
        if start_node < 0 || end_node < 0 {
            return Vector2::new(cursor_x, cursor_y);
        }
        let Some(sim) = &self.sim else {
            return Vector2::new(cursor_x, cursor_y);
        };
        let control = sim
            .roads
            .quadratic_control_aligned_to_node_tangents(
                start_node as u32,
                end_node as u32,
                [cursor_x, cursor_y],
            )
            .unwrap_or([cursor_x, cursor_y]);
        Vector2::new(control[0], control[1])
    }

    #[func]
    fn get_road_node_count(&self) -> u32 {
        self.sim
            .as_ref()
            .map(|s| s.roads.nodes.len() as u32)
            .unwrap_or(0)
    }

    #[func]
    fn get_road_profiles(&self) -> Array<VarDictionary> {
        let mut out = Array::<VarDictionary>::new();
        let Some(sim) = &self.sim else {
            return out;
        };
        for profile in &sim.roads.profiles {
            let mut item = VarDictionary::new();
            item.set("id", profile.id as i64);
            item.set("name", profile.name.clone());
            item.set("category", profile.category.clone());
            item.set("width", profile.width);
            item.set(
                "lanes",
                (profile.lane_count_on(0) + profile.lane_count_on(1)) as i32,
            );
            item.set("left_lanes", profile.lane_count_on(0) as i32);
            item.set("right_lanes", profile.lane_count_on(1) as i32);
            item.set(
                "direction",
                match profile.effective_direction() {
                    RoadDirection::TwoWay => "two_way",
                    RoadDirection::OneWayAToB => "one_way_a_to_b",
                    RoadDirection::OneWayBToA => "one_way_b_to_a",
                },
            );
            item.set("speed_limit", profile.speed_limit);
            item.set("surface", profile.surface.clone());
            item.set("sidewalk_width", profile.sidewalk_width);
            item.set("shoulder_width", profile.shoulder_width);
            item.set("left_sidewalk_width", profile.sidewalk_width_on(0));
            item.set("right_sidewalk_width", profile.sidewalk_width_on(1));
            item.set("left_shoulder_width", profile.shoulder_width_on(0));
            item.set("right_shoulder_width", profile.shoulder_width_on(1));
            item.set("median_width", profile.median_width);
            item.set("terrain_blend_width", profile.terrain_blend_width);
            item.set("terrain_offset", profile.terrain_offset);
            item.set("carriageway_width", profile.carriageway_width());
            item.set("lane_width", profile.lane_width());
            item.set("center_marking_style", profile.center_marking_style.clone());
            item.set("center_marking_color", profile.center_marking_color.clone());
            item.set("lane_marking_style", profile.lane_marking_style.clone());
            item.set("lane_marking_color", profile.lane_marking_color.clone());
            item.set("edge_marking_color", profile.edge_marking_color.clone());
            item.set("curb_height", profile.curb_height);
            item.set("curb_width", profile.curb_width);
            out.push(&item);
        }
        out
    }

    #[func]
    fn create_road_profile(
        &mut self,
        name: GString,
        category: GString,
        width: f32,
        left_lanes: i32,
        right_lanes: i32,
        direction: GString,
        speed_limit: f32,
        surface: GString,
        sidewalks: Vector2,
        shoulders: Vector2,
        markings: PackedStringArray,
        curb: Vector2,
        terrain_adjustments: Vector2,
    ) -> i64 {
        let Some(sim) = self.sim.as_mut() else {
            return -1;
        };
        let direction = match direction.to_string().as_str() {
            "one_way_a_to_b" => RoadDirection::OneWayAToB,
            "one_way_b_to_a" => RoadDirection::OneWayBToA,
            _ => RoadDirection::TwoWay,
        };
        let left = left_lanes.clamp(0, 32) as u8;
        let right = right_lanes.clamp(0, 32) as u8;
        let profile = RoadProfile {
            id: 0,
            name: name.to_string(),
            category: category.to_string(),
            width,
            lanes: (left as u16 + right as u16).min(32) as u8,
            left_lanes: Some(left),
            right_lanes: Some(right),
            direction,
            speed_limit,
            surface: surface.to_string(),
            sidewalk_width: (sidewalks.x + sidewalks.y) * 0.5,
            shoulder_width: (shoulders.x + shoulders.y) * 0.5,
            left_sidewalk_width: Some(sidewalks.x),
            right_sidewalk_width: Some(sidewalks.y),
            left_shoulder_width: Some(shoulders.x),
            right_shoulder_width: Some(shoulders.y),
            median_width: 0.0,
            terrain_blend_width: terrain_adjustments.x,
            terrain_offset: terrain_adjustments.y,
            center_marking_style: markings[0].to_string(),
            center_marking_color: markings[1].to_string(),
            lane_marking_style: markings[2].to_string(),
            lane_marking_color: markings[3].to_string(),
            edge_marking_color: markings[4].to_string(),
            curb_height: curb.x,
            curb_width: curb.y,
        };
        match sim.roads.add_profile(profile) {
            Ok(id) => id as i64,
            Err(error) => {
                godot_warn!("create_road_profile failed: {}", error);
                -1
            }
        }
    }

    #[func]
    fn update_road_profile(
        &mut self,
        id: i64,
        name: GString,
        category: GString,
        width: f32,
        left_lanes: i32,
        right_lanes: i32,
        direction: GString,
        speed_limit: f32,
        surface: GString,
        sidewalks: Vector2,
        shoulders: Vector2,
        markings: PackedStringArray,
        curb: Vector2,
        terrain_adjustments: Vector2,
    ) -> bool {
        if id < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        let direction = match direction.to_string().as_str() {
            "one_way_a_to_b" => RoadDirection::OneWayAToB,
            "one_way_b_to_a" => RoadDirection::OneWayBToA,
            _ => RoadDirection::TwoWay,
        };
        let Some(mut profile) = sim.roads.get_profile(id as u32).cloned() else {
            return false;
        };
        let left = left_lanes.clamp(0, 32) as u8;
        let right = right_lanes.clamp(0, 32) as u8;
        profile.name = name.to_string();
        profile.category = category.to_string();
        profile.width = width;
        profile.lanes = (left as u16 + right as u16).min(32) as u8;
        profile.left_lanes = Some(left);
        profile.right_lanes = Some(right);
        profile.direction = direction;
        profile.speed_limit = speed_limit;
        profile.surface = surface.to_string();
        profile.sidewalk_width = (sidewalks.x + sidewalks.y) * 0.5;
        profile.shoulder_width = (shoulders.x + shoulders.y) * 0.5;
        profile.left_sidewalk_width = Some(sidewalks.x);
        profile.right_sidewalk_width = Some(sidewalks.y);
        profile.left_shoulder_width = Some(shoulders.x);
        profile.right_shoulder_width = Some(shoulders.y);
        profile.terrain_blend_width = terrain_adjustments.x;
        profile.terrain_offset = terrain_adjustments.y;
        profile.center_marking_style = markings[0].to_string();
        profile.center_marking_color = markings[1].to_string();
        profile.lane_marking_style = markings[2].to_string();
        profile.lane_marking_color = markings[3].to_string();
        profile.edge_marking_color = markings[4].to_string();
        profile.curb_height = curb.x;
        profile.curb_width = curb.y;
        match sim.update_road_profile(id as u32, profile) {
            Ok(()) => true,
            Err(error) => {
                godot_warn!("update_road_profile failed: {}", error);
                false
            }
        }
    }

    #[func]
    fn delete_road_profile(&mut self, id: i64) -> bool {
        if id < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        match sim.roads.delete_profile(id as u32) {
            Ok(()) => true,
            Err(error) => {
                godot_warn!("delete_road_profile failed: {}", error);
                false
            }
        }
    }

    #[func]
    fn set_road_segment_profile(&mut self, segment_id: i64, profile_id: i64) -> bool {
        if segment_id < 0 || profile_id < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        sim.set_road_segment_profile(segment_id as u32, profile_id as u32)
    }

    #[func]
    fn get_road_segment_count(&self) -> u32 {
        self.sim
            .as_ref()
            .map(|s| s.roads.segments.len() as u32)
            .unwrap_or(0)
    }
    #[func]
    fn remove_trailing_orphan_nodes(&mut self) -> i32 {
        let Some(sim) = self.sim.as_mut() else {
            return 0;
        };
        sim.roads.remove_trailing_orphan_nodes() as i32
    }

    #[func]
    fn cancel_road_nodes(&mut self, node_ids: PackedInt32Array) -> i32 {
        let Some(sim) = self.sim.as_mut() else {
            return 0;
        };
        let ids: Vec<u32> = (0..node_ids.len())
            .filter_map(|index| {
                let id = node_ids[index];
                (id >= 0).then_some(id as u32)
            })
            .collect();
        sim.cancel_road_nodes(&ids) as i32
    }
    #[func]
    fn prune_orphan_road_nodes(&mut self) -> i32 {
        let Some(sim) = self.sim.as_mut() else {
            return 0;
        };
        sim.roads.prune_orphan_nodes() as i32
    }
    /// 3 floats per node: x, y, id. For debug rendering / picking.
    /// id as f32 is exact up to 16M — more than enough.
    #[func]
    fn get_road_nodes_buffer(&self) -> PackedFloat32Array {
        let Some(s) = &self.sim else {
            return PackedFloat32Array::new();
        };
        let mut buf = Vec::with_capacity(s.roads.nodes.len() * 3);
        for n in &s.roads.nodes {
            buf.extend_from_slice(&[n.pos[0], n.pos[1], n.id as f32]);
        }
        PackedFloat32Array::from(buf.as_slice())
    }
    #[func]
    fn get_road_tangents_at_node(&self, node_id: i64) -> PackedVector2Array {
        if node_id < 0 {
            return PackedVector2Array::new();
        }
        let Some(sim) = &self.sim else {
            return PackedVector2Array::new();
        };
        let tangents: Vec<Vector2> = sim
            .roads
            .road_tangents_at_node(node_id as u32)
            .into_iter()
            .map(|tangent| Vector2::new(tangent[0], tangent[1]))
            .collect();
        PackedVector2Array::from(tangents.as_slice())
    }
    #[func]
    fn get_road_segments_buffer(&self) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        road_mesh_data_to_dictionary(build_road_mesh_data(&sim.roads, &sim.terrain, None))
    }
    #[func]
    fn get_terrain_chunk_count(&self) -> Vector2i {
        match &self.sim {
            Some(s) => Vector2i::new(s.terrain.chunks_x() as i32, s.terrain.chunks_y() as i32),
            None => Vector2i::new(0, 0),
        }
    }
    #[func]
    fn get_dirty_terrain_chunks(&self) -> PackedInt32Array {
        let Some(sim) = &self.sim else {
            return PackedInt32Array::new();
        };
        let indices: Vec<i32> = sim
            .terrain
            .dirty_chunk_indices()
            .map(|index| index as i32)
            .collect();
        PackedInt32Array::from(indices.as_slice())
    }

    #[func]
    fn acknowledge_terrain_chunk(&mut self, cx: i32, cy: i32, revision: u32) {
        let Some(sim) = self.sim.as_mut() else {
            return;
        };
        if cx < 0
            || cy < 0
            || (cx as u32) >= sim.terrain.chunks_x()
            || (cy as u32) >= sim.terrain.chunks_y()
        {
            return;
        }
        let index = (cy as u32 * sim.terrain.chunks_x() + cx as u32) as usize;
        sim.terrain.acknowledge_chunk_upload(index, revision);
    }

    #[func]
    fn get_terrain_chunk_revision(&self, cx: i32, cy: i32) -> u32 {
        let Some(s) = &self.sim else {
            return 0;
        };
        if cx < 0
            || cy < 0
            || (cx as u32) >= s.terrain.chunks_x()
            || (cy as u32) >= s.terrain.chunks_y()
        {
            return 0;
        }
        let index = (cy as u32 * s.terrain.chunks_x() + cx as u32) as usize;
        s.terrain.chunk_revision(index)
    }

    /// (level, x, z) triplets of the terrain tiles to draw from a camera
    /// position, farthest first.
    #[func]
    fn select_terrain_tiles(&self, camera: Vector3) -> PackedInt32Array {
        let Some(s) = &self.sim else {
            return PackedInt32Array::new();
        };
        let distance = |id: &sim::TileId| {
            let size = s.terrain.cell_size * (sim::TERRAIN_CHUNK_CELLS << id.level) as f32;
            let x = s.terrain.origin[0] + (id.x as f32 + 0.5) * size - camera.x;
            let z = s.terrain.origin[1] + (id.z as f32 + 0.5) * size - camera.z;
            x * x + z * z
        };
        let mut selected = s.terrain.select_tiles([camera.x, camera.y, camera.z]);
        selected.sort_by(|a, b| distance(b).total_cmp(&distance(a)));
        let tiles: Vec<i32> = selected
            .iter()
            .flat_map(|id| [id.level as i32, id.x, id.z])
            .collect();
        PackedInt32Array::from(tiles.as_slice())
    }

    #[func]
    fn get_terrain_tile(&self, level: i32, x: i32, z: i32) -> VarDictionary {
        let Some(s) = &self.sim else {
            return VarDictionary::new();
        };
        if !(0..=15).contains(&level) {
            return VarDictionary::new();
        }
        let m = s.terrain.tile_mesh(sim::TileId {
            level: level as u32,
            x,
            z,
        });

        let positions: Vec<Vector3> = m
            .positions
            .iter()
            .map(|p| Vector3::new(p[0], p[1], p[2]))
            .collect();
        let normals: Vec<Vector3> = m
            .normals
            .iter()
            .map(|n| Vector3::new(n[0], n[1], n[2]))
            .collect();
        let uvs: Vec<Vector2> = m.uvs.iter().map(|u| Vector2::new(u[0], u[1])).collect();

        let mut out = VarDictionary::new();
        out.set("positions", &PackedVector3Array::from(positions.as_slice()));
        out.set("normals", &PackedVector3Array::from(normals.as_slice()));
        out.set("uvs", &PackedVector2Array::from(uvs.as_slice()));
        out.set("indices", &PackedInt32Array::from(m.indices.as_slice()));
        out.set(
            "lod2_indices",
            &PackedInt32Array::from(m.lod2_indices.as_slice()),
        );
        out.set(
            "lod4_indices",
            &PackedInt32Array::from(m.lod4_indices.as_slice()),
        );
        out.set("lod2_error", m.lod2_error);
        out.set("lod4_error", m.lod4_error);
        let size = s.terrain.cell_size * (sim::TERRAIN_CHUNK_CELLS << level) as f32;
        out.set(
            "chunk_origin",
            Vector3::new(
                s.terrain.origin[0] + (x as f32 + 0.5) * size,
                0.0,
                s.terrain.origin[1] + (z as f32 + 0.5) * size,
            ),
        );
        out
    }

    /// [min_x, min_z, max_x, max_z] of the buildable area.
    #[func]
    fn get_terrain_extent(&self) -> Vector4 {
        self.sim.as_ref().map_or(Vector4::ZERO, |s| {
            let e = s.terrain.extent();
            Vector4::new(e[0], e[1], e[2], e[3])
        })
    }

    /// [min_x, min_z, max_x, max_z] of everything drawn.
    #[func]
    fn get_terrain_world_extent(&self) -> Vector4 {
        self.sim.as_ref().map_or(Vector4::ZERO, |s| {
            let e = s.terrain.world_extent();
            Vector4::new(e[0], e[1], e[2], e[3])
        })
    }

    /// Water surface height in metres, or -1 for a dry world.
    #[func]
    fn get_terrain_water_level(&self) -> f32 {
        self.sim
            .as_ref()
            .and_then(|s| s.terrain.map())
            .and_then(|map| map.water_level_m)
            .unwrap_or(-1.0)
    }

    /// Lake and river surfaces as a world-space triangle list.
    #[func]
    fn get_terrain_water_surface(&self) -> PackedVector3Array {
        self.sim.as_ref().and_then(|s| s.terrain.map()).map_or_else(
            PackedVector3Array::new,
            |map| {
                map.water_surface
                    .iter()
                    .map(|&[x, y, z]| Vector3::new(x, y, z))
                    .collect()
            },
        )
    }

    #[func]
    fn raycast_terrain(
        &self,
        origin_x: f32,
        origin_y: f32,
        origin_z: f32,
        dir_x: f32,
        dir_y: f32,
        dir_z: f32,
        max_distance: f32,
    ) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        let Some(hit) = sim.terrain.raycast_surface(
            [origin_x, origin_y, origin_z],
            [dir_x, dir_y, dir_z],
            max_distance,
        ) else {
            return VarDictionary::new();
        };
        let mut out = VarDictionary::new();
        out.set("x", hit[0]);
        out.set("y", hit[1]);
        out.set("z", hit[2]);
        out
    }

    #[func]
    fn get_terrain_height(&self, x: f32, z: f32) -> f32 {
        self.sim
            .as_ref()
            .map(|s| s.terrain.height_at_mesh_surface(x, z))
            .unwrap_or(0.0)
    }
    #[func]
    fn get_terrain_slope_degrees(&self, x: f32, z: f32) -> f32 {
        self.sim
            .as_ref()
            .and_then(|s| s.terrain.slope_degrees_at(x, z))
            .unwrap_or(-1.0)
    }
    #[func]
    fn get_terrain_contour_lines(
        &self,
        interval_m: f32,
        center_x: f32,
        center_z: f32,
    ) -> PackedVector3Array {
        let Some(sim) = &self.sim else {
            return PackedVector3Array::new();
        };
        let lines: Vec<Vector3> = sim
            .terrain
            .contour_segments(interval_m, 128, [center_x, center_z])
            .iter()
            .map(|point| Vector3::new(point[0], point[1], point[2]))
            .collect();
        PackedVector3Array::from(lines.as_slice())
    }

    #[func]
    fn apply_terrain_brush_sweep(
        &mut self,
        stroke_id: i64,
        start_x: f32,
        start_z: f32,
        end_x: f32,
        end_z: f32,
        radius_m: f32,
        strength: f32,
        mode: i32,
        target_height_m: f32,
    ) -> i32 {
        if stroke_id < 0 {
            godot_error!("apply_terrain_brush_sweep: stroke id must be non-negative");
            return -1;
        }
        if self.terrain_stroke_id != Some(stroke_id) {
            godot_error!("apply_terrain_brush_sweep: begin the matching terrain stroke first");
            return -1;
        }
        let mode = match mode {
            0 => sim::TerrainBrushMode::Raise,
            1 => sim::TerrainBrushMode::Lower,
            2 => sim::TerrainBrushMode::Smooth,
            3 => sim::TerrainBrushMode::Flatten,
            4 => sim::TerrainBrushMode::Level,
            _ => {
                godot_error!("apply_terrain_brush_sweep: unsupported brush mode {mode}");
                return -1;
            }
        };
        let Some(sim) = self.sim.as_mut() else {
            godot_error!("apply_terrain_brush_sweep: no sim loaded");
            return -1;
        };
        sim.terrain.apply_brush_sweep(
            sim::EditSource::PlayerBrush(stroke_id as u64),
            [start_x, start_z],
            [end_x, end_z],
            radius_m,
            strength,
            mode,
            target_height_m,
        ) as i32
    }

    #[func]
    fn begin_terrain_stroke(&mut self, stroke_id: i64) -> bool {
        if stroke_id < 0 || self.sim.is_none() || self.terrain_stroke_id.is_some() {
            return false;
        }
        let _ = self.current_road_mesh_revision();
        self.terrain_stroke_id = Some(stroke_id);
        true
    }

    #[func]
    fn finish_terrain_stroke(&mut self, stroke_id: i64) -> bool {
        if self.terrain_stroke_id != Some(stroke_id) {
            return false;
        }
        self.terrain_stroke_id = None;
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        if sim
            .terrain
            .edits
            .iter()
            .any(|batch| batch.source == sim::EditSource::PlayerBrush(stroke_id as u64))
        {
            sim.sync_roads_terrain();
        }
        let _ = self.current_road_mesh_revision();
        true
    }

    #[func]
    fn undo_terrain_stroke(&mut self, stroke_id: i64) -> bool {
        if stroke_id < 0 {
            godot_error!("undo_terrain_stroke: stroke id must be non-negative");
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            godot_error!("undo_terrain_stroke: no sim loaded");
            return false;
        };
        if self.terrain_stroke_id == Some(stroke_id) {
            self.terrain_stroke_id = None;
        }
        let revision = sim.terrain.revision;
        sim.terrain
            .revert_source(sim::EditSource::PlayerBrush(stroke_id as u64));
        let changed = sim.terrain.revision != revision;
        if changed {
            sim.sync_roads_terrain();
        }
        changed
    }
    #[func]
    fn spawn_civs(&mut self, n: i32) -> i32 {
        if n <= 0 {
            return 0;
        }
        let Some(sim) = self.sim.as_mut() else {
            return 0;
        };
        let mut added = 0;
        for _ in 0..n {
            if sim.spawn_civ(false).is_none() {
                break;
            }
            added += 1;
        }
        added
    }

    #[func]
    fn get_civ_count(&self) -> i32 {
        self.sim.as_ref().map(|s| s.civ_count() as i32).unwrap_or(0)
    }
    #[func]
    fn save_world(&self) -> bool {
        let Some(sim) = self.sim.as_ref() else {
            godot_error!("save_world: no sim loaded");
            return false;
        };
        let Some(path) = self.loaded_path.as_deref() else {
            godot_error!("save_world: no loaded_path set");
            return false;
        };
        match sim.save(path) {
            Ok(()) => {
                godot_print!("bridge: saved to {}", path);
                true
            }
            Err(e) => {
                godot_error!("bridge: save failed: {}", e);
                false
            }
        }
    }

    #[func]
    fn get_loaded_path(&self) -> String {
        self.loaded_path.clone().unwrap_or_default()
    }
    #[func]
    fn get_debug_paths_buffer(&self) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        let terrain = &sim.terrain;
        let roads = &sim.roads;
        let mut lane_lines: Vec<Vector3> = Vec::new();
        let mut sidewalk_lines: Vec<Vector3> = Vec::new();
        let mut one_way_arrows: Vec<Vector3> = Vec::new();
        let mut road_trim_nodes = HashSet::new();
        let mut sidewalk_trim_nodes = HashSet::new();
        let mut lane_connections = Vec::new();
        let mut sidewalk_corners = Vec::new();
        const STEP: f32 = 4.0;
        const H_OFF: f32 = 0.15;

        // Debug geometry follows the same successfully-built junctions as the
        // road renderer: stop approach vectors at the mouth, then draw explicit
        // lane and sidewalk connections through the junction.
        for node in &roads.nodes {
            if let Some(triangles) = roads.junction_triangles(node.id, terrain) {
                if !triangles.is_empty() {
                    road_trim_nodes.insert(node.id);
                    lane_connections.extend(roads.lane_connections(node.id, terrain));
                }
            }
            if let Some(corners) = roads.junction_corners(node.id, terrain) {
                sidewalk_trim_nodes.insert(node.id);
                sidewalk_corners.extend(corners);
            }
        }

        for seg in &roads.segments {
            let Some(profile) = roads.get_profile(seg.profile_id) else {
                continue;
            };
            let length = seg.length;
            if length <= 0.0 {
                continue;
            }
            let road_start = if road_trim_nodes.contains(&seg.a) {
                roads.junction_trim_distance(seg.a, seg.id).unwrap_or(0.0)
            } else {
                0.0
            };
            let road_end = if road_trim_nodes.contains(&seg.b) {
                (length - roads.junction_trim_distance(seg.b, seg.id).unwrap_or(0.0))
                    .max(road_start)
            } else {
                length
            };
            let n = (((road_end - road_start) / STEP).ceil() as usize).max(1);
            for side in 0..2u8 {
                let lane_count = profile.lane_count_on(side);
                for lane in 0..lane_count {
                    let mut prev: Option<Vector3> = None;
                    for i in 0..=n {
                        let d = road_start + (road_end - road_start) * i as f32 / n as f32;
                        let p = roads.lane_point_on_side(seg.id, side, lane, d);
                        let h = roads.height_at_distance(seg.id, d, terrain) + H_OFF;
                        let point = Vector3::new(p[0], h, p[1]);
                        if let Some(previous) = prev {
                            lane_lines.push(previous);
                            lane_lines.push(point);
                        }
                        prev = Some(point);
                    }
                }
                if profile.sidewalk_width_on(side) > 0.01 {
                    let sidewalk_start = if sidewalk_trim_nodes.contains(&seg.a) {
                        roads
                            .junction_sidewalk_trim_distance(seg.a, seg.id, side)
                            .unwrap_or(0.0)
                    } else {
                        0.0
                    };
                    let sidewalk_end = if sidewalk_trim_nodes.contains(&seg.b) {
                        (length
                            - roads
                                .junction_sidewalk_trim_distance(seg.b, seg.id, side)
                                .unwrap_or(0.0))
                        .max(sidewalk_start)
                    } else {
                        length
                    };
                    let sidewalk_steps =
                        (((sidewalk_end - sidewalk_start) / STEP).ceil() as usize).max(1);
                    let mut prev: Option<Vector3> = None;
                    for i in 0..=sidewalk_steps {
                        let d = sidewalk_start
                            + (sidewalk_end - sidewalk_start) * i as f32 / sidewalk_steps as f32;
                        let p = roads.sidewalk_point(seg.id, side, d);
                        let h = roads.height_at_distance(seg.id, d, terrain) + H_OFF;
                        let point = Vector3::new(p[0], h, p[1]);
                        if let Some(previous) = prev {
                            sidewalk_lines.push(previous);
                            sidewalk_lines.push(point);
                        }
                        prev = Some(point);
                    }
                }
            }

            // Only one-way roads receive direction arrows. Keep arrows outside
            // the trimmed junction footprint as well.
            let arrow_side = match profile.effective_direction() {
                RoadDirection::OneWayAToB => Some((1u8, 1.0f32)),
                RoadDirection::OneWayBToA => Some((0u8, -1.0f32)),
                RoadDirection::TwoWay => None,
            };
            if let Some((side, direction_sign)) = arrow_side {
                if profile.lane_count_on(side) > 0 {
                    let lateral = if side == 0 {
                        profile.left_carriageway_width() * 0.5
                    } else {
                        -profile.right_carriageway_width() * 0.5
                    };
                    let mut d = (road_start + 10.0).max(10.0);
                    while d < road_end - 4.0 {
                        let (center, tangent) = roads.centerline_at(seg.id, d);
                        let dir = [tangent[0] * direction_sign, tangent[1] * direction_sign];
                        let road_left = [-tangent[1], tangent[0]];
                        let side_vec = [-dir[1], dir[0]];
                        let origin = [
                            center[0] + road_left[0] * lateral,
                            center[1] + road_left[1] * lateral,
                        ];
                        let h = roads.height_at_distance(seg.id, d, terrain) + 0.28;
                        let tip = [origin[0] + dir[0] * 1.1, origin[1] + dir[1] * 1.1];
                        let stem = [origin[0] - dir[0] * 0.65, origin[1] - dir[1] * 0.65];
                        let wing_base = [origin[0] + dir[0] * 0.45, origin[1] + dir[1] * 0.45];
                        let wing = 0.42;
                        let left = [
                            wing_base[0] + side_vec[0] * wing,
                            wing_base[1] + side_vec[1] * wing,
                        ];
                        let right = [
                            wing_base[0] - side_vec[0] * wing,
                            wing_base[1] - side_vec[1] * wing,
                        ];
                        one_way_arrows.push(Vector3::new(stem[0], h, stem[1]));
                        one_way_arrows.push(Vector3::new(tip[0], h, tip[1]));
                        one_way_arrows.push(Vector3::new(tip[0], h, tip[1]));
                        one_way_arrows.push(Vector3::new(left[0], h, left[1]));
                        one_way_arrows.push(Vector3::new(tip[0], h, tip[1]));
                        one_way_arrows.push(Vector3::new(right[0], h, right[1]));
                        d += 22.0;
                    }
                }
            }
        }

        // Lane connectors are real solver output, not straight extensions of
        // the approach lanes. Keep each connector as a separate line segment.
        for connection in lane_connections {
            for pair in connection.points.windows(2) {
                let a = pair[0];
                let b = pair[1];
                lane_lines.push(Vector3::new(a[0], a[1] + H_OFF, a[2]));
                lane_lines.push(Vector3::new(b[0], b[1] + H_OFF, b[2]));
            }
        }
        for corner in sidewalk_corners {
            // The sidewalk debug path represents the pedestrian centerline,
            // not both edges of the paved strip.
            let centerline: Vec<[f32; 3]> = corner
                .walk_inner
                .iter()
                .zip(corner.walk_outer.iter())
                .map(|(inner, outer)| {
                    [
                        (inner[0] + outer[0]) * 0.5,
                        (inner[1] + outer[1]) * 0.5,
                        (inner[2] + outer[2]) * 0.5,
                    ]
                })
                .collect();
            for pair in centerline.windows(2) {
                let a = pair[0];
                let b = pair[1];
                sidewalk_lines.push(Vector3::new(a[0], a[1] + H_OFF, a[2]));
                sidewalk_lines.push(Vector3::new(b[0], b[1] + H_OFF, b[2]));
            }
        }

        for node in &sim.roads.nodes {
            for connection in sim.roads.dead_end_lane_connections(node.id, &sim.terrain) {
                push_debug_path(&mut lane_lines, &connection.points, H_OFF);
            }
            if let Some(points) = sim.roads.dead_end_sidewalk_loop(node.id, &sim.terrain) {
                push_debug_path(&mut sidewalk_lines, &points, H_OFF);
            }
        }

        let mut out = VarDictionary::new();
        out.set(
            "lane_lines",
            &PackedVector3Array::from(lane_lines.as_slice()),
        );
        out.set(
            "sidewalk_lines",
            &PackedVector3Array::from(sidewalk_lines.as_slice()),
        );
        out.set(
            "one_way_arrows",
            &PackedVector3Array::from(one_way_arrows.as_slice()),
        );
        out
    }

    #[func]
    fn inspect_civ(&self, civ_id: u32) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        let Some(view) = sim.find_by_id(civ_id) else {
            return VarDictionary::new();
        };
        let mut out = VarDictionary::new();
        out.set("id", view.id as i32);
        out.set("alive", view.alive);
        out.set("female", view.female);
        out.set("native_born", view.native_born);
        out.set("eq", view.eq);
        out.set("aptitude", view.aptitude);
        out.set("given_name", view.given_name);
        out.set("surname", view.surname);
        out.set("birth_surname", view.birth_surname);
        if let Some(dt) = view.death_tick {
            out.set("death_tick", dt as i64);
        }
        out
    }
    #[func]
    fn get_civ_route_buffer(&self, civ_id: u32) -> PackedVector3Array {
        let Some(sim) = &self.sim else {
            return PackedVector3Array::new();
        };
        let Some(idx) = sim.civ_ids.iter().position(|&c| c == civ_id) else {
            return PackedVector3Array::new();
        };
        let route = &sim.civ_route[idx];
        if route.positions.is_empty() {
            return PackedVector3Array::new();
        }

        let p = route.progress;
        let start_idx = route.cum_dist.partition_point(|&d| d <= p);

        let mut out: Vec<Vector3> = Vec::new();
        if start_idx == 0 {
            for pos in &route.positions {
                let h = sim.terrain.height_at(pos[0], pos[1]) + 0.2;
                out.push(Vector3::new(pos[0], h, pos[1]));
            }
        } else if start_idx >= route.positions.len() {
            let pos = *route.positions.last().unwrap();
            let h = sim.terrain.height_at(pos[0], pos[1]) + 0.2;
            out.push(Vector3::new(pos[0], h, pos[1]));
        } else {
            let d0 = route.cum_dist[start_idx - 1];
            let d1 = route.cum_dist[start_idx];
            let t = if (d1 - d0).abs() > 1e-6 {
                (p - d0) / (d1 - d0)
            } else {
                0.0
            };
            let pos0 = route.positions[start_idx - 1];
            let pos1 = route.positions[start_idx];
            let cur = [
                pos0[0] + (pos1[0] - pos0[0]) * t,
                pos0[1] + (pos1[1] - pos0[1]) * t,
            ];
            let h = sim.terrain.height_at(cur[0], cur[1]) + 0.2;
            out.push(Vector3::new(cur[0], h, cur[1]));
            for k in start_idx..route.positions.len() {
                let pos = route.positions[k];
                let h = sim.terrain.height_at(pos[0], pos[1]) + 0.2;
                out.push(Vector3::new(pos[0], h, pos[1]));
            }
        }

        PackedVector3Array::from(out.as_slice())
    }

    #[func]
    fn pick_civ_at(&self, x: f32, y: f32, radius: f32) -> i32 {
        let Some(sim) = &self.sim else {
            return -1;
        };
        let mut best_id = -1i32;
        let mut best_sq = radius * radius;
        for i in 0..sim.civ_ids.len() {
            let pos = sim.civ_pos[i];
            let dx = pos[0] - x;
            let dy = pos[1] - y;
            let sq = dx * dx + dy * dy;
            if sq < best_sq {
                best_sq = sq;
                best_id = sim.civ_ids[i] as i32;
            }
        }
        best_id
    }
    #[func]
    fn spawn_civs_at_road(&mut self, n: i32) -> i32 {
        if n <= 0 {
            return 0;
        }
        let Some(sim) = self.sim.as_mut() else {
            return 0;
        };
        let node_count = sim.roads.nodes.len();
        if node_count < 2 {
            return 0;
        }
        let mut added = 0;
        for _ in 0..n {
            let key = sim.next_civ_id as u64;
            let r = sim::stable_random(key, sim::EVENT_SPAWN_AT_NODE, sim.world_seed);
            let start_idx = (r as usize) % node_count;
            let r2 = sim::stable_random(key, sim::EVENT_SPAWN_AT_NODE_END, sim.world_seed);
            let mut end_idx = (r2 as usize) % node_count;
            if end_idx == start_idx {
                end_idx = (end_idx + 1) % node_count;
            }
            // The random choices above are vector positions; convert them to
            // persistent IDs before crossing the simulation API boundary.
            let start_node_id = sim.roads.nodes[start_idx].id;
            let end_node_id = sim.roads.nodes[end_idx].id;
            let Some(end_pos) = sim.roads.get_node(end_node_id).map(|node| node.pos) else {
                continue;
            };
            let Some(id) = sim.spawn_civ_at_node(start_node_id, false) else {
                break;
            };
            if let Some(idx) = sim.civ_ids.iter().position(|&c| c == id) {
                sim.civ_target[idx] = end_pos;
                sim.assign_route(idx);
            }
            added += 1;
        }
        added
    }
    #[func]
    fn split_road_segment(&mut self, seg_id: i32, d: f32) -> i32 {
        if seg_id < 0 {
            return -1;
        }
        let Some(sim) = self.sim.as_mut() else {
            return -1;
        };
        match sim.split_road_segment(seg_id as u32, d) {
            Some(node_id) => node_id as i32,
            None => {
                godot_warn!("split_road_segment failed (seg={}, d={})", seg_id, d);
                -1
            }
        }
    }

    #[func]
    fn closest_road_segment(&self, x: f32, y: f32, radius: f32) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        let Some((seg_id, d, wp)) = sim.roads.closest_segment([x, y], radius) else {
            return VarDictionary::new();
        };
        let mut out = VarDictionary::new();
        let Some(seg) = sim.roads.get_segment(seg_id) else {
            return VarDictionary::new();
        };
        let t = if seg.length > 0.0 {
            (d / seg.length).clamp(0.01, 0.99)
        } else {
            0.5
        };
        out.set("seg_id", seg_id as i32);
        out.set("d", d);
        out.set("t", t);
        out.set("world_x", wp[0]);
        out.set("world_y", wp[1]);
        out
    }
    #[func]
    fn ray_hit_road(
        &self,
        origin_x: f32,
        origin_y: f32,
        dir_x: f32,
        dir_y: f32,
        max_range: f32,
    ) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        match sim
            .roads
            .ray_hit_road([origin_x, origin_y], [dir_x, dir_y], max_range)
        {
            Some((seg_id, d, wp)) => {
                let mut out = VarDictionary::new();
                out.set("seg_id", seg_id as i32);
                out.set("d", d);
                out.set("world_x", wp[0]);
                out.set("world_y", wp[1]);
                out
            }
            None => VarDictionary::new(),
        }
    }
    #[func]
    fn ray_hit_road_from_node(
        &self,
        node_id: i64,
        dir_x: f32,
        dir_y: f32,
        max_range: f32,
    ) -> VarDictionary {
        if node_id < 0 {
            return VarDictionary::new();
        }
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        match sim
            .roads
            .ray_hit_road_from_node(node_id as u32, [dir_x, dir_y], max_range)
        {
            Some((seg_id, d, wp)) => {
                let mut out = VarDictionary::new();
                out.set("seg_id", seg_id as i32);
                out.set("d", d);
                out.set("world_x", wp[0]);
                out.set("world_y", wp[1]);
                out
            }
            None => VarDictionary::new(),
        }
    }
    #[func]
    fn pick_road_node(&self, x: f32, y: f32, radius: f32) -> VarDictionary {
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        let Some(id) = sim.roads.pick_node([x, y], radius) else {
            return VarDictionary::new();
        };
        let pos = sim.roads.get_node(id).map(|n| n.pos).unwrap_or([0.0, 0.0]);
        let mut out = VarDictionary::new();
        out.set("id", id as i32);
        out.set("x", pos[0]);
        out.set("y", pos[1]);
        out
    }

    #[func]
    fn delete_road_segment(&mut self, seg_id: i32) -> bool {
        if seg_id < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        sim.delete_road_segment(seg_id as u32)
    }

    #[func]
    fn delete_road_node(&mut self, node_id: i32) -> bool {
        if node_id < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        sim.delete_road_node(node_id as u32)
    }

    #[func]
    fn move_road_node(&mut self, node_id: i32, x: f32, y: f32) -> bool {
        if node_id < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        sim.move_road_node(node_id as u32, [x, y])
    }

    #[func]
    fn move_road_nodes(
        &mut self,
        ids: PackedInt32Array,
        xs: PackedFloat32Array,
        ys: PackedFloat32Array,
    ) -> i32 {
        let Some(sim) = self.sim.as_mut() else {
            return 0;
        };
        let n = ids.len().min(xs.len()).min(ys.len());
        let mut moves: Vec<(u32, [f32; 2])> = Vec::with_capacity(n);
        for i in 0..n {
            if ids[i] < 0 {
                continue;
            }
            moves.push((ids[i] as u32, [xs[i], ys[i]]));
        }
        sim.move_road_nodes(&moves) as i32
    }

    #[func]
    fn drag_road_segment(&mut self, seg_id: i32, t0: f32, x: f32, y: f32) -> bool {
        if seg_id < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        sim.drag_road_segment_to(seg_id as u32, t0.clamp(0.01, 0.99), [x, y])
    }

    #[func]
    fn get_road_segment_curve_controls(&self, seg_id: i32) -> PackedVector2Array {
        if seg_id < 0 {
            return PackedVector2Array::new();
        }
        let Some(sim) = &self.sim else {
            return PackedVector2Array::new();
        };
        let controls: Vec<Vector2> = sim
            .roads
            .segment_curve_controls(seg_id as u32)
            .into_iter()
            .map(|point| Vector2::new(point[0], point[1]))
            .collect();
        PackedVector2Array::from(controls.as_slice())
    }

    #[func]
    fn get_road_segment_endpoints(&self, seg_id: i32) -> PackedVector2Array {
        if seg_id < 0 {
            return PackedVector2Array::new();
        }
        let Some(sim) = &self.sim else {
            return PackedVector2Array::new();
        };
        let Some(segment) = sim.roads.get_segment(seg_id as u32) else {
            return PackedVector2Array::new();
        };
        let (Some(a), Some(b)) = (sim.roads.get_node(segment.a), sim.roads.get_node(segment.b))
        else {
            return PackedVector2Array::new();
        };
        PackedVector2Array::from(&[
            Vector2::new(a.pos[0], a.pos[1]),
            Vector2::new(b.pos[0], b.pos[1]),
        ])
    }

    #[func]
    fn set_road_segment_curve_control(
        &mut self,
        seg_id: i32,
        control_index: i32,
        x: f32,
        y: f32,
    ) -> bool {
        if seg_id < 0 || control_index < 0 {
            return false;
        }
        let Some(sim) = self.sim.as_mut() else {
            return false;
        };
        sim.set_road_segment_curve_control(seg_id as u32, control_index as usize, [x, y])
    }

    #[func]
    fn split_road_segment_at(&mut self, x: f32, y: f32, radius: f32) -> VarDictionary {
        let Some(sim) = self.sim.as_mut() else {
            return VarDictionary::new();
        };
        let Some((new_node, new_seg)) = sim.split_road_segment_at_pos([x, y], radius) else {
            return VarDictionary::new();
        };
        let mut out = VarDictionary::new();
        out.set("new_node_id", new_node as i32);
        out.set("new_seg_id", new_seg as i32);
        out
    }

    /// Highlight ribbon for a single segment — slightly wider + slightly higher
    /// than the road ribbon. Used by select_editor and destruction_editor for
    /// hover/selected tints. Only top surface (no thickness).
    #[func]
    fn get_segment_highlight_mesh(&self, seg_id: i32) -> VarDictionary {
        if seg_id < 0 {
            return VarDictionary::new();
        }
        let Some(sim) = &self.sim else {
            return VarDictionary::new();
        };
        let Some(seg) = sim.roads.get_segment(seg_id as u32) else {
            return VarDictionary::new();
        };
        let Some(rt) = sim.roads.get_profile(seg.profile_id) else {
            return VarDictionary::new();
        };
        let half_width = rt.width * 0.5 + 0.8;
        let length = seg.length;
        if length <= 0.0 {
            return VarDictionary::new();
        }

        const STEP: f32 = 0.5;
        const OFFSET_Y: f32 = 0.12;
        let n = ((length / STEP).ceil() as i32).max(1) as usize;

        let mut positions: Vec<Vector3> = Vec::new();
        let mut indices: Vec<i32> = Vec::new();

        for i in 0..=n {
            let d = length * (i as f32) / (n as f32);
            let (center, tangent) = sim.roads.centerline_at(seg_id as u32, d);
            let left = [-tangent[1], tangent[0]];
            let h = sim.roads.height_at_distance(seg_id as u32, d, &sim.terrain) + OFFSET_Y;
            let lx = center[0] + left[0] * half_width;
            let lz = center[1] + left[1] * half_width;
            let rx = center[0] - left[0] * half_width;
            let rz = center[1] - left[1] * half_width;
            positions.push(Vector3::new(lx, h, lz));
            positions.push(Vector3::new(rx, h, rz));
        }

        for i in 0..n {
            let a = (i as i32) * 2;
            let b = a + 1;
            let c = a + 2;
            let d_idx = a + 3;
            indices.extend_from_slice(&[a, b, c, b, d_idx, c]);
        }

        let mut out = VarDictionary::new();
        out.set("positions", &PackedVector3Array::from(positions.as_slice()));
        out.set("indices", &PackedInt32Array::from(indices.as_slice()));
        out
    }
}

#[cfg(test)]
mod road_surface_geometry_tests {
    use super::*;

    #[test]
    fn tight_curve_uses_one_bounded_frame_for_road_curb_and_sidewalk() {
        let mut roads = sim::Roads::default();
        let a = roads.add_node([0.0, 0.0]);
        let b = roads.add_node([0.05, 0.05]);
        let segment = roads
            .add_curved_segment(a, b, 0, [0.03, 0.0], [0.05, 0.03])
            .unwrap();
        let length = roads.get_segment(segment).unwrap().length;
        let mut maximum = 1.0f32;
        for i in 0..=200 {
            let distance = length * i as f32 / 200.0;
            let (_, _, _, miter) = roads.cross_section_frame(segment, distance);
            maximum = maximum.max(miter);
        }
        assert!(
            maximum <= 1.08001,
            "lateral surfaces must share the same bounded miter, got {maximum}"
        );
        assert!(
            maximum >= 1.079,
            "the tight-curve test must exercise the miter limit, got {maximum}"
        );
    }

    #[test]
    fn flat_road_has_upward_normal() {
        let normal = road_grade_normal([0.0, 1.0], 4.0, 4.0, 0.5);
        assert!((normal.x).abs() < 1.0e-6);
        assert!((normal.y - 1.0).abs() < 1.0e-6);
        assert!((normal.z).abs() < 1.0e-6);
    }

    #[test]
    fn graded_road_normal_is_perpendicular_to_surface_direction() {
        let tangent = [0.0, 1.0];
        let rise = 0.5;
        let run = 5.0;
        let normal = road_grade_normal(tangent, 0.0, rise, run);
        let surface_direction = Vector3::new(tangent[0], rise / run, tangent[1]);
        assert!(normal.dot(surface_direction).abs() < 1.0e-5);
        assert!(normal.y > 0.0);
        assert!(normal.z < 0.0);
    }

    #[test]
    fn rounded_curb_profile_bulges_roadward_and_normals_follow_the_bevel() {
        let (mid_x, mid_y) = curb_profile_point(0.5);
        assert!(
            mid_x < 0.5,
            "bevel should roll back toward the road, not into the sidewalk"
        );
        assert!(mid_y > 0.5, "rounded bevel should rise through its middle");
        let lateral = Vector3::new(1.0, 0.0, 0.0);
        let foot = curb_profile_normal(lateral, 0.3, 0.15, 0.0);
        let middle = curb_profile_normal(lateral, 0.3, 0.15, 0.5);
        let top = curb_profile_normal(lateral, 0.3, 0.15, 1.0);
        assert!(foot.x < -0.99 && foot.y.abs() < 1e-5);
        assert!(middle.x < 0.0 && middle.y > 0.0);
        assert!(top.y > 0.99 && top.x.abs() < 1e-5);
    }
}

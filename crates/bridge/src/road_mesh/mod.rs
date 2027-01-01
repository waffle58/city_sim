//! Meshes of the player's roads, built per chunk on a worker thread.

mod chunks;
mod dead_end;
mod junction_marks;
mod markings;
mod sidewalks;
mod surface;

use std::collections::HashSet;

use godot::prelude::*;

pub(crate) use chunks::*;
use markings::*;
use sidewalks::*;
use surface::*;

/// Largest height a terrain blend face may span, metres.
const MAX_BLEND_DROP: f32 = 1.5;

#[derive(Default)]
pub(crate) struct RoadMeshData {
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

pub(crate) fn build_road_mesh_data(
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
            let mut carriageway = dead_end::Batch {
                positions: surface_positions,
                normals: surface_normals,
                uvs: surface_uvs,
                indices: surface_indices,
            };
            // Concrete is shared by several layers, so those are built apart.
            let mut concrete = dead_end::Mesh::default();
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
            dead_end::append(
                end,
                profile,
                terrain,
                &mut dead_end::Batches {
                    carriageway: carriageway.reborrow(),
                    concrete: concrete.batch(),
                    sidewalk: dead_end::Batch {
                        positions: &mut sidewalk_positions,
                        normals: &mut sidewalk_normals,
                        uvs: &mut sidewalk_uvs,
                        indices: &mut sidewalk_indices,
                    },
                    blend: dead_end::Batch {
                        positions: &mut terrain_blend_positions,
                        normals: &mut terrain_blend_normals,
                        uvs: &mut terrain_blend_uvs,
                        indices: &mut terrain_blend_indices,
                    },
                    edge_line: dead_end::Batch {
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
        // Lane lines stop short of the crosswalk and stop line.
        let marks = junction_marks::plan(roads, seg, [start_trim, end_trim]);
        let line_start = (geometry_start + marks.setback[0]).min(geometry_end);
        let line_end = (geometry_end - marks.setback[1]).max(line_start);
        junction_marks::append(
            roads,
            terrain,
            seg,
            &marks,
            &mut marking_positions,
            &mut marking_normals,
            &mut marking_uvs,
            &mut marking_indices,
        );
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
    // A blend strip under a raised road would hang as a wall in front of its
    // bank or piers (drawn by road_structures.gd), so leave those faces out.
    terrain_blend_indices = terrain_blend_indices
        .chunks_exact(3)
        .filter(|triangle| {
            let y = |i: usize| terrain_blend_positions[triangle[i] as usize].y;
            let (a, b, c) = (y(0), y(1), y(2));
            a.max(b).max(c) - a.min(b).min(c) <= MAX_BLEND_DROP
        })
        .flatten()
        .copied()
        .collect();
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

pub(crate) fn road_mesh_data_to_dictionary(data: RoadMeshData) -> VarDictionary {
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

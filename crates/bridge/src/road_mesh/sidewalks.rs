//! Kerbs, sidewalks and their slab joints.

use godot::prelude::*;

use super::*;

pub(super) fn curb_profile_point(t: f32) -> (f32, f32) {
    // The lower bevel rolls roadward before rising into the sidewalk.
    let angle = t.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2;
    (1.0 - angle.cos(), angle.sin())
}

pub(super) fn curb_profile_normal(lateral: Vector3, width: f32, height: f32, t: f32) -> Vector3 {
    let lateral = lateral.normalized();
    let angle = t * std::f32::consts::FRAC_PI_2;
    (-lateral * (height * angle.cos()) + Vector3::new(0.0, width * angle.sin(), 0.0)).normalized()
}

pub(super) fn sidewalk_joint_distances(start: f32, end: f32, spacing: f32) -> Vec<f32> {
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

pub(super) fn first_corner_joint_offset(start_v: f32, direction: f32, spacing: f32) -> f32 {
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

pub(super) fn append_sidewalk_joint(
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

pub(super) fn append_sidewalk_joint_pattern(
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

pub(super) fn append_curb_strip(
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

pub(super) fn append_sidewalk_end_cap(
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

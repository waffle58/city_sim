//! Quads, frames and tangents shared by the road mesh parts.

use godot::prelude::*;

pub(super) const ROAD_OFFSET_Y: f32 = 0.055;

pub(super) fn road_grade_normal(
    tangent: [f32; 2],
    before_height: f32,
    after_height: f32,
    sample_distance: f32,
) -> Vector3 {
    let slope = (after_height - before_height) / sample_distance.max(0.001);
    Vector3::new(-slope * tangent[0], 1.0, -slope * tangent[1]).normalized()
}

pub(super) fn road_cross_section_frame(
    roads: &sim::Roads,
    seg_id: u32,
    distance: f32,
) -> ([f32; 2], [f32; 2], [f32; 2], f32) {
    roads.cross_section_frame(seg_id, distance)
}

/// Emit a quad only when it has a finite, non-degenerate normal.
pub(super) fn push_quad(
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

pub(super) fn push_quad_uv(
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

pub(super) fn push_quad_with_normals_uv(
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

pub(super) fn append_terrain_blend_strip(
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

pub(super) fn generate_surface_tangents(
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

#[cfg(test)]
mod road_surface_geometry_tests {
    use super::*;
    use crate::road_mesh::{curb_profile_normal, curb_profile_point};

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

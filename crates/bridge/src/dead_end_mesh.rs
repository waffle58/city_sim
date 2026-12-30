//! Surfaces of the turnaround that closes a road end. Each layer of the road's
//! cross-section is swept around a half circle from one side to the other.

use godot::prelude::*;

use super::{
    ROAD_OFFSET_Y, curb_profile_normal, curb_profile_point, push_quad, push_quad_with_normals_uv,
};

const EDGE_LINE_INSET: f32 = 0.16;
const EDGE_LINE_HALF_WIDTH: f32 = 0.075;
const JOINT_SPACING: f32 = 1.5;
const JOINT_HALF_WIDTH: f32 = 0.018;

pub(super) struct Batch<'a> {
    pub positions: &'a mut Vec<Vector3>,
    pub normals: &'a mut Vec<Vector3>,
    pub uvs: &'a mut Vec<Vector2>,
    pub indices: &'a mut Vec<i32>,
}

/// Owned buffers for a layer whose destination is already borrowed.
#[derive(Default)]
pub(super) struct Mesh {
    positions: Vec<Vector3>,
    normals: Vec<Vector3>,
    uvs: Vec<Vector2>,
    indices: Vec<i32>,
}

impl Mesh {
    pub fn batch(&mut self) -> Batch<'_> {
        Batch {
            positions: &mut self.positions,
            normals: &mut self.normals,
            uvs: &mut self.uvs,
            indices: &mut self.indices,
        }
    }

    pub fn append_to(
        self,
        positions: &mut Vec<Vector3>,
        normals: &mut Vec<Vector3>,
        uvs: &mut Vec<Vector2>,
        indices: &mut Vec<i32>,
    ) {
        let base = positions.len() as i32;
        positions.extend(self.positions);
        normals.extend(self.normals);
        uvs.extend(self.uvs);
        indices.extend(self.indices.into_iter().map(|index| index + base));
    }
}

impl Batch<'_> {
    pub fn reborrow(&mut self) -> Batch<'_> {
        Batch {
            positions: self.positions,
            normals: self.normals,
            uvs: self.uvs,
            indices: self.indices,
        }
    }

    fn quad(&mut self, quad: [Vector3; 4]) {
        push_quad(self.positions, self.normals, self.uvs, self.indices, quad);
    }

    /// Fill between two arcs sampled at the same angles.
    fn band(&mut self, inner: &[Vector3], outer: &[Vector3]) {
        for i in 1..inner.len() {
            self.quad([inner[i - 1], inner[i], outer[i], outer[i - 1]]);
        }
    }

    /// Like `band`, but sharing paired vertices with smooth normals.
    fn strip(&mut self, inner: &[Vector3], outer: &[Vector3], uv: impl Fn(usize, bool) -> Vector2) {
        let base = self.positions.len();
        for i in 0..inner.len() {
            let next = (i + 1).min(inner.len() - 1);
            let previous = i.saturating_sub(1);
            let along = outer[next] + inner[next] - outer[previous] - inner[previous];
            let normal = (outer[i] - inner[i]).cross(along).normalized_or_zero();
            let normal = if normal.y < 0.0 { -normal } else { normal };
            self.positions.extend([inner[i], outer[i]]);
            self.normals.extend([normal, normal]);
            self.uvs.extend([uv(i, false), uv(i, true)]);
        }
        for i in 0..inner.len() - 1 {
            let a = base + i * 2;
            for mut triangle in [[a, a + 2, a + 1], [a + 1, a + 2, a + 3]] {
                let [p, q, r] = triangle.map(|index| self.positions[index]);
                // Front faces point up when the geometric cross points down.
                if (q - p).cross(r - p).y > 0.0 {
                    triangle.swap(1, 2);
                }
                self.indices.extend(triangle.map(|index| index as i32));
            }
        }
    }
}

pub(super) struct Batches<'a> {
    pub carriageway: Batch<'a>,
    pub concrete: Batch<'a>,
    pub sidewalk: Batch<'a>,
    pub blend: Batch<'a>,
    pub edge_line: Batch<'a>,
}

pub(super) fn append(
    end: &sim::DeadEnd,
    profile: &sim::RoadProfile,
    terrain: &sim::Terrain,
    batches: &mut Batches,
) {
    let [left, right] = [profile.cross_section_on(0), profile.cross_section_on(1)];
    let arc = |from: f32, to: f32, lift: f32| -> Vec<Vector3> {
        end.arc(from, to)
            .into_iter()
            .map(|p| Vector3::new(p[0], p[1] + lift, p[2]))
            .collect()
    };
    let surface = ROAD_OFFSET_Y;
    let walk = ROAD_OFFSET_Y + profile.curb_height;

    let carriageway = arc(left.carriageway_edge, right.carriageway_edge, surface);
    let middle = (left.carriageway_edge + right.carriageway_edge) * 0.5;
    let hub = Vector3::new(
        end.position[0] + end.left[0] * middle,
        end.height + surface,
        end.position[1] + end.left[1] * middle,
    );
    for pair in carriageway.windows(2) {
        batches.carriageway.quad([hub, pair[0], pair[1], hub]);
    }

    batches.concrete.band(
        &arc(left.shoulder_inner, right.shoulder_inner, surface + 0.002),
        &arc(left.shoulder_outer, right.shoulder_outer, surface + 0.002),
    );

    let has_curb = (left.curb_outer - left.curb_inner).abs() > 0.001
        || (right.curb_outer - right.curb_inner).abs() > 0.001;
    if has_curb && profile.curb_height > 0.0 {
        append_curb(end, left, right, profile.curb_height, &mut batches.concrete);
    }

    let inner = arc(left.sidewalk_inner, right.sidewalk_inner, walk);
    let outer = arc(left.sidewalk_outer, right.sidewalk_outer, walk);
    // Road-local UVs, as on the straight sidewalk, so the brushing runs across.
    let mut travelled = vec![end.distance];
    for pair in outer.windows(2) {
        travelled.push(travelled[travelled.len() - 1] + pair[0].distance_to(pair[1]));
    }
    batches.sidewalk.strip(&inner, &outer, |i, is_outer| {
        let lateral = if is_outer {
            left.sidewalk_outer
        } else {
            left.sidewalk_inner
        };
        Vector2::new(lateral, travelled[i])
    });
    append_joints(&inner, &outer, &mut batches.sidewalk);

    let blend = profile.terrain_blend_width;
    if blend > 0.001 {
        let ground: Vec<Vector3> = end
            .arc(left.sidewalk_outer + blend, right.sidewalk_outer - blend)
            .into_iter()
            .map(|p| {
                Vector3::new(
                    p[0],
                    terrain.height_at_mesh_surface(p[0], p[2]) + 0.012,
                    p[2],
                )
            })
            .collect();
        batches.blend.strip(&outer, &ground, |i, is_outer| {
            let p = if is_outer { ground[i] } else { outer[i] };
            Vector2::new(p.x, p.z)
        });
    }

    if left.carriageway_edge > 0.1 && right.carriageway_edge < -0.1 {
        let line = |offset: f32| {
            arc(
                left.carriageway_edge - EDGE_LINE_INSET + offset,
                right.carriageway_edge + EDGE_LINE_INSET - offset,
                // Same height as the straight road markings.
                0.085,
            )
        };
        batches
            .edge_line
            .band(&line(-EDGE_LINE_HALF_WIDTH), &line(EDGE_LINE_HALF_WIDTH));
    }
}

fn append_curb(
    end: &sim::DeadEnd,
    left: sim::RoadSideCrossSection,
    right: sim::RoadSideCrossSection,
    height: f32,
    batch: &mut Batch,
) {
    const PROFILE_STEPS: usize = 12;
    let foot = end.arc(left.curb_inner, right.curb_inner);
    let top = end.arc(left.curb_outer, right.curb_outer);
    let vertex = |i: usize, t: f32| {
        let (x, y) = curb_profile_point(t);
        let lateral = Vector3::new(top[i][0] - foot[i][0], 0.0, top[i][2] - foot[i][2]);
        let position = Vector3::new(
            foot[i][0],
            foot[i][1] + ROAD_OFFSET_Y + height * y,
            foot[i][2],
        ) + lateral * x;
        let normal = curb_profile_normal(lateral, lateral.length(), height, t);
        (position, normal, Vector2::new(position.x, position.z))
    };
    for i in 1..foot.len() {
        for step in 0..PROFILE_STEPS {
            let t0 = step as f32 / PROFILE_STEPS as f32;
            let t1 = (step + 1) as f32 / PROFILE_STEPS as f32;
            let corners = [
                vertex(i - 1, t0),
                vertex(i, t0),
                vertex(i, t1),
                vertex(i - 1, t1),
            ];
            push_quad_with_normals_uv(
                batch.positions,
                batch.normals,
                batch.uvs,
                batch.indices,
                corners.map(|c| c.0),
                corners.map(|c| c.1),
                corners.map(|c| c.2),
            );
        }
    }
}

/// Slab joints at the same spacing as the straight sidewalk.
fn append_joints(inner: &[Vector3], outer: &[Vector3], batch: &mut Batch) {
    let lift = Vector3::new(0.0, 0.004, 0.0);
    let mut travelled = 0.0;
    let mut next = JOINT_SPACING;
    for i in 1..outer.len() {
        let step = outer[i].distance_to(outer[i - 1]);
        let along = (outer[i] - outer[i - 1]).normalized_or_zero() * JOINT_HALF_WIDTH;
        while step > 1e-4 && next <= travelled + step {
            let t = (next - travelled) / step;
            let a = inner[i - 1].lerp(inner[i], t) + lift;
            let b = outer[i - 1].lerp(outer[i], t) + lift;
            batch.quad([a - along, a + along, b + along, b - along]);
            next += JOINT_SPACING;
        }
        travelled += step;
    }
}

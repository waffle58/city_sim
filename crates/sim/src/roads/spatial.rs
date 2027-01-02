//! Spatial index over nodes and segments, with picking and ray hits.

use super::*;

const ROAD_SPATIAL_CELL_SIZE: f32 = 32.0;
// Straight roads are stored as two endpoints. Add intermediate index samples so
// long segments remain discoverable away from their endpoints.
pub(super) const ROAD_SEGMENT_INDEX_SPACING: f32 = 8.0;
pub(super) const ROAD_SEGMENT_INDEX_PADDING: f32 = ROAD_SEGMENT_INDEX_SPACING * 0.5 + 0.1;

#[derive(Clone, Debug, Default)]
pub(super) struct SpatialBuckets {
    cells: HashMap<(i32, i32), Vec<u32>>,
}

impl SpatialBuckets {
    fn cell(p: [f32; 2]) -> (i32, i32) {
        (
            (p[0] / ROAD_SPATIAL_CELL_SIZE).floor() as i32,
            (p[1] / ROAD_SPATIAL_CELL_SIZE).floor() as i32,
        )
    }

    fn insert(&mut self, id: u32, p: [f32; 2]) {
        self.cells.entry(Self::cell(p)).or_default().push(id);
    }

    fn candidates_aabb(&self, min: [f32; 2], max: [f32; 2]) -> Vec<u32> {
        let (x0, y0) = Self::cell(min);
        let (x1, y1) = Self::cell(max);
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                if let Some(ids) = self.cells.get(&(x, y)) {
                    for &id in ids {
                        if seen.insert(id) {
                            out.push(id);
                        }
                    }
                }
            }
        }
        out.sort_unstable();
        out
    }

    fn candidates(&self, p: [f32; 2], r: f32) -> Vec<u32> {
        let r = r.max(0.0);
        self.candidates_aabb([p[0] - r, p[1] - r], [p[0] + r, p[1] + r])
    }
}

pub(super) fn stale_spatial_revision() -> Cell<u32> {
    Cell::new(u32::MAX)
}

fn edge_crosses_aabb(a: [f32; 2], b: [f32; 2], min: [f32; 2], max: [f32; 2]) -> bool {
    let (mut enter, mut exit) = (0.0_f32, 1.0_f32);
    for axis in 0..2 {
        let delta = b[axis] - a[axis];
        if delta == 0.0 {
            if a[axis] < min[axis] || a[axis] > max[axis] {
                return false;
            }
            continue;
        }
        let near = (min[axis] - a[axis]) / delta;
        let far = (max[axis] - a[axis]) / delta;
        enter = enter.max(near.min(far));
        exit = exit.min(near.max(far));
    }
    enter <= exit
}

/// Project a point onto a baked centerline and return its cumulative distance,
/// projected point, and squared separation. Shared by road picking and distance queries.
pub(super) fn closest_point_on_polyline(
    samples: &[[f32; 2]],
    sample_dist: &[f32],
    pos: [f32; 2],
) -> Option<(f32, [f32; 2], f32)> {
    if samples.len() < 2 || sample_dist.len() != samples.len() {
        return None;
    }
    let mut best: Option<(f32, [f32; 2], f32)> = None;
    for i in 0..samples.len() - 1 {
        let p0 = samples[i];
        let p1 = samples[i + 1];
        let dx = p1[0] - p0[0];
        let dy = p1[1] - p0[1];
        let length_sq = dx * dx + dy * dy;
        if length_sq <= 1e-12 {
            continue;
        }
        let t = (((pos[0] - p0[0]) * dx + (pos[1] - p0[1]) * dy) / length_sq).clamp(0.0, 1.0);
        let point = [p0[0] + dx * t, p0[1] + dy * t];
        let ox = pos[0] - point[0];
        let oy = pos[1] - point[1];
        let distance_sq = ox * ox + oy * oy;
        let distance = sample_dist[i] + t * (sample_dist[i + 1] - sample_dist[i]);
        if best.map_or(true, |(_, _, best_sq)| distance_sq < best_sq) {
            best = Some((distance, point, distance_sq));
        }
    }
    best
}

impl Roads {
    fn node_candidates(&self, pos: [f32; 2], radius: f32) -> Vec<u32> {
        if self.node_buckets_revision.get() != self.revision {
            let mut grid = SpatialBuckets::default();
            for node in &self.nodes {
                grid.insert(node.id, node.pos);
            }
            *self.node_buckets.borrow_mut() = Arc::new(grid);
            self.node_buckets_revision.set(self.revision);
        }
        self.node_buckets.borrow().candidates(pos, radius)
    }
    fn rebuild_segment_buckets_if_needed(&self) {
        if self.segment_buckets_revision.get() != self.geometry_revision {
            let mut grid = SpatialBuckets::default();
            for seg in &self.segments {
                for pair in seg.samples.windows(2) {
                    let a = pair[0];
                    let b = pair[1];
                    let dx = b[0] - a[0];
                    let dy = b[1] - a[1];
                    let length = (dx * dx + dy * dy).sqrt();
                    let steps = (length / ROAD_SEGMENT_INDEX_SPACING).ceil().max(1.0) as usize;
                    for step in 0..=steps {
                        let t = step as f32 / steps as f32;
                        grid.insert(seg.id, [a[0] + dx * t, a[1] + dy * t]);
                    }
                }
            }
            *self.segment_buckets.borrow_mut() = Arc::new(grid);
            self.segment_buckets_revision.set(self.geometry_revision);
        }
    }
    pub(super) fn segment_candidates(&self, pos: [f32; 2], radius: f32) -> Vec<u32> {
        self.rebuild_segment_buckets_if_needed();
        self.segment_buckets.borrow().candidates(pos, radius)
    }
    fn segment_candidates_aabb(&self, min: [f32; 2], max: [f32; 2]) -> Vec<u32> {
        self.rebuild_segment_buckets_if_needed();
        let pad = ROAD_SEGMENT_INDEX_PADDING;
        self.segment_buckets
            .borrow()
            .candidates_aabb([min[0] - pad, min[1] - pad], [max[0] + pad, max[1] + pad])
    }

    pub fn closest_segment(&self, pos: [f32; 2], max_radius: f32) -> Option<(u32, f32, [f32; 2])> {
        let mut best: Option<(u32, f32, [f32; 2], f32)> = None;
        let candidates =
            self.segment_candidates(pos, max_radius.max(0.0) + ROAD_SEGMENT_INDEX_PADDING);
        for seg_id in candidates {
            let Some(seg) = self.get_segment(seg_id) else {
                continue;
            };
            let Some((d, point, distance_sq)) =
                closest_point_on_polyline(&seg.samples, &seg.sample_dist, pos)
            else {
                continue;
            };
            let dist = distance_sq.sqrt();
            if dist > max_radius {
                continue;
            }
            match &best {
                None => best = Some((seg.id, d, point, dist)),
                Some((_, _, _, best_dist)) if dist < *best_dist => {
                    best = Some((seg.id, d, point, dist))
                }
                _ => {}
            }
        }
        best.map(|(id, d, wp, _)| (id, d, wp))
    }

    /// Nearest node within `radius`. Node pick priority (callers should try this before segment).
    fn node_candidates_aabb(&self, min: [f32; 2], max: [f32; 2]) -> Vec<u32> {
        if self.node_buckets_revision.get() != self.revision {
            let mut rebuilt = SpatialBuckets::default();
            for node in &self.nodes {
                rebuilt.insert(node.id, node.pos);
            }
            *self.node_buckets.borrow_mut() = Arc::new(rebuilt);
            self.node_buckets_revision.set(self.revision);
        }
        self.node_buckets.borrow().candidates_aabb(min, max)
    }

    /// Stable node IDs whose positions fall inside the supplied world-space box.
    pub fn node_ids_in_aabb(&self, min: [f32; 2], max: [f32; 2]) -> Vec<u32> {
        self.node_candidates_aabb(min, max)
            .into_iter()
            .filter(|id| {
                self.get_node(*id).is_some_and(|node| {
                    node.pos[0] >= min[0]
                        && node.pos[0] <= max[0]
                        && node.pos[1] >= min[1]
                        && node.pos[1] <= max[1]
                })
            })
            .collect()
    }

    /// Stable segment IDs with at least one baked sample inside the supplied box.
    /// Callers should expand the box by a sample interval before exact filtering.
    pub fn segment_ids_in_aabb(&self, min: [f32; 2], max: [f32; 2]) -> Vec<u32> {
        self.segment_candidates_aabb(min, max)
            .into_iter()
            .filter(|id| {
                self.get_segment(*id).is_some_and(|segment| {
                    // Test whole edges: a straight road is only two samples.
                    segment
                        .samples
                        .windows(2)
                        .any(|edge| edge_crosses_aabb(edge[0], edge[1], min, max))
                })
            })
            .collect()
    }

    pub fn pick_node(&self, pos: [f32; 2], radius: f32) -> Option<u32> {
        let mut best_id: Option<u32> = None;
        let mut best_sq = radius * radius;
        for node_id in self.node_candidates(pos, radius) {
            let Some(node) = self.get_node(node_id) else {
                continue;
            };
            let dx = node.pos[0] - pos[0];
            let dy = node.pos[1] - pos[1];
            let sq = dx * dx + dy * dy;
            if sq < best_sq {
                best_sq = sq;
                best_id = Some(node.id);
            }
        }
        best_id
    }

    pub fn ray_hit_road(
        &self,
        origin: [f32; 2],
        dir: [f32; 2],
        max_range: f32,
    ) -> Option<(u32, f32, [f32; 2])> {
        self.ray_hit_road_excluding_node(origin, dir, max_range, None)
    }

    pub fn ray_hit_road_from_node(
        &self,
        node_id: u32,
        dir: [f32; 2],
        max_range: f32,
    ) -> Option<(u32, f32, [f32; 2])> {
        let origin = self.get_node(node_id)?.pos;
        self.ray_hit_road_excluding_node(origin, dir, max_range, Some(node_id))
    }

    fn ray_hit_road_excluding_node(
        &self,
        origin: [f32; 2],
        dir: [f32; 2],
        max_range: f32,
        ignored_node: Option<u32>,
    ) -> Option<(u32, f32, [f32; 2])> {
        let dir_len = (dir[0] * dir[0] + dir[1] * dir[1]).sqrt();
        if dir_len < 1e-6 {
            return None;
        }
        let dx = dir[0] / dir_len;
        let dy = dir[1] / dir_len;

        const MIN_T: f32 = 1.0;
        let mut best: Option<(u32, f32, [f32; 2], f32)> = None;

        let end = [origin[0] + dx * max_range, origin[1] + dy * max_range];
        let candidates = self.segment_candidates_aabb(
            [origin[0].min(end[0]) - 0.5, origin[1].min(end[1]) - 0.5],
            [origin[0].max(end[0]) + 0.5, origin[1].max(end[1]) + 0.5],
        );
        for seg_id in candidates {
            let Some(seg) = self.get_segment(seg_id) else {
                continue;
            };
            if ignored_node.is_some_and(|node_id| seg.a == node_id || seg.b == node_id) {
                continue;
            }
            if seg.samples.len() < 2 {
                continue;
            }
            for i in 0..seg.samples.len() - 1 {
                let e = seg.samples[i];
                let f = seg.samples[i + 1];
                let ex = f[0] - e[0];
                let ey = f[1] - e[1];
                let det = ex * dy - dx * ey;
                if det.abs() < 1e-6 {
                    continue;
                }
                let ox = e[0] - origin[0];
                let oy = e[1] - origin[1];
                let t = (ex * oy - ey * ox) / det;
                let u = (dx * oy - dy * ox) / det;
                if u < 0.0 || u > 1.0 {
                    continue;
                }
                if t < MIN_T || t > max_range {
                    continue;
                }
                let hit = [origin[0] + dx * t, origin[1] + dy * t];
                let dist_along =
                    seg.sample_dist[i] + u * (seg.sample_dist[i + 1] - seg.sample_dist[i]);
                match &best {
                    None => best = Some((seg.id, dist_along, hit, t)),
                    Some((_, _, _, bt)) if t < *bt => best = Some((seg.id, dist_along, hit, t)),
                    _ => {}
                }
            }
        }
        best.map(|(sid, d, hp, _)| (sid, d, hp))
    }
}

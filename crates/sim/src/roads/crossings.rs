//! Crossings with existing roads and placement that joins them.

use super::grading::{FOLLOW_ROAD_MAX_GRADE, SAMPLE_SPACING};
use super::*;
use crate::junction::CORNER_RADIUS;

impl Roads {
    pub fn find_crossings(
        &self,
        new_samples: &[[f32; 2]],
        new_sample_dist: &[f32],
    ) -> Vec<(f32, u32, f32, [f32; 2])> {
        let mut crossings = Vec::new();
        if new_samples.len() < 2 {
            return crossings;
        }
        let new_total = *new_sample_dist.last().unwrap_or(&0.0);
        // Straight roads are stored as endpoint pairs, so the segment index
        // samples their length every 8 m. Expand by half that interval to ensure
        // a crossing between index samples still retrieves the owning segment.
        let mut candidate_ids = HashSet::new();
        for pair in new_samples.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let length = (dx * dx + dy * dy).sqrt();
            let steps = (length / ROAD_SEGMENT_INDEX_SPACING).ceil().max(1.0) as usize;
            for step in 0..=steps {
                let t = step as f32 / steps as f32;
                let sample = [a[0] + dx * t, a[1] + dy * t];
                candidate_ids.extend(self.segment_candidates(sample, ROAD_SEGMENT_INDEX_PADDING));
            }
        }
        for seg_id in candidate_ids {
            let Some(seg) = self.get_segment(seg_id) else {
                continue;
            };
            if seg.samples.len() < 2 {
                continue;
            }
            for i in 0..new_samples.len() - 1 {
                let p1 = new_samples[i];
                let p2 = new_samples[i + 1];
                for j in 0..seg.samples.len() - 1 {
                    let q1 = seg.samples[j];
                    let q2 = seg.samples[j + 1];
                    if let Some((t, u, hit)) = Self::line_segment_intersection(p1, p2, q1, q2) {
                        let new_d =
                            new_sample_dist[i] + t * (new_sample_dist[i + 1] - new_sample_dist[i]);
                        let existing_d =
                            seg.sample_dist[j] + u * (seg.sample_dist[j + 1] - seg.sample_dist[j]);
                        // Keep intersections near an existing road endpoint. The
                        // topology pass reuses that endpoint node instead of splitting
                        // off a tiny segment. Only candidate-road endpoints are ignored.
                        if new_d < 0.5 || new_d > new_total - 0.5 {
                            continue;
                        }
                        crossings.push((new_d, seg.id, existing_d, hit));
                    }
                }
            }
        }
        // Adjacent baked sample pairs can report the same crossing. Deduplicate
        // along each existing segment, not globally by the last spatial point:
        // two distinct roads may legitimately meet at the same junction.
        crossings.sort_by(|a, b| {
            a.1.cmp(&b.1)
                .then_with(|| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal))
        });
        let mut deduped: Vec<(f32, u32, f32, [f32; 2])> = Vec::new();
        for crossing in crossings {
            let duplicate = deduped.last().map_or(false, |last| {
                if last.1 != crossing.1 {
                    return false;
                }
                let along_delta = (last.2 - crossing.2).abs();
                let dx = last.3[0] - crossing.3[0];
                let dy = last.3[1] - crossing.3[1];
                along_delta < 0.05 && dx * dx + dy * dy < 0.0025
            });
            if !duplicate {
                deduped.push(crossing);
            }
        }
        deduped.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        deduped
    }

    fn endpoint_road_direction(&self, node_id: u32) -> Option<[f32; 2]> {
        let (_, seg_id) = self.neighbors(node_id).first().copied()?;
        let seg = self.get_segment(seg_id)?;
        let pa = self.node_pos(seg.a);
        let pb = self.node_pos(seg.b);
        let dx = pb[0] - pa[0];
        let dy = pb[1] - pa[1];
        let l = (dx * dx + dy * dy).sqrt();
        if l < 1e-6 {
            return None;
        }
        let sign = if seg.a == node_id { 1.0 } else { -1.0 };
        Some([dx / l * sign, dy / l * sign])
    }

    pub fn snap_curve_endpoint(&self, node_id: u32, ctrl_pos: [f32; 2]) -> [f32; 2] {
        let p = match self.get_node(node_id) {
            Some(n) => n.pos,
            None => return ctrl_pos,
        };
        let Some(road_dir) = self.endpoint_road_direction(node_id) else {
            return ctrl_pos;
        };
        let perp = [-road_dir[1], road_dir[0]];
        let delta = [ctrl_pos[0] - p[0], ctrl_pos[1] - p[1]];
        let dist = (delta[0] * delta[0] + delta[1] * delta[1]).sqrt();
        if dist < 1e-6 {
            return ctrl_pos;
        }
        let dot = delta[0] * perp[0] + delta[1] * perp[1];
        let sign = if dot >= 0.0 { 1.0 } else { -1.0 };
        [p[0] + perp[0] * dist * sign, p[1] + perp[1] * dist * sign]
    }

    /// Return the intersection points for a proposed segment without mutating
    /// the graph. The editor uses this same calculation as the commit path.
    fn line_segments_overlap(p1: [f32; 2], p2: [f32; 2], q1: [f32; 2], q2: [f32; 2]) -> bool {
        let px = (p2[0] - p1[0]) as f64;
        let py = (p2[1] - p1[1]) as f64;
        let qx = (q2[0] - q1[0]) as f64;
        let qy = (q2[1] - q1[1]) as f64;
        let plen = (px * px + py * py).sqrt();
        let qlen = (qx * qx + qy * qy).sqrt();
        if plen < 1e-6 || qlen < 1e-6 {
            return false;
        }
        let cross_dir = px * qy - py * qx;
        let ox = (q1[0] - p1[0]) as f64;
        let oy = (q1[1] - p1[1]) as f64;
        let cross_offset = ox * py - oy * px;
        if cross_dir.abs() > plen * qlen * 1e-7 || cross_offset.abs() > plen * 0.01 {
            return false;
        }
        let q0 = (ox * px + oy * py) / (plen * plen);
        let q1t = (((q2[0] - p1[0]) as f64) * px + ((q2[1] - p1[1]) as f64) * py) / (plen * plen);
        let overlap_start = 0.0f64.max(q0.min(q1t));
        let overlap_end = 1.0f64.min(q0.max(q1t));
        (overlap_end - overlap_start) * plen > 0.5
    }

    fn has_collinear_overlap(&self, samples: &[[f32; 2]]) -> bool {
        let mut candidate_ids = HashSet::new();
        for pair in samples.windows(2) {
            let a = pair[0];
            let b = pair[1];
            let dx = b[0] - a[0];
            let dy = b[1] - a[1];
            let length = (dx * dx + dy * dy).sqrt();
            let steps = (length / ROAD_SEGMENT_INDEX_SPACING).ceil().max(1.0) as usize;
            for step in 0..=steps {
                let t = step as f32 / steps as f32;
                let sample = [a[0] + dx * t, a[1] + dy * t];
                candidate_ids.extend(self.segment_candidates(sample, ROAD_SEGMENT_INDEX_PADDING));
            }
        }
        for segment_id in candidate_ids {
            let Some(existing) = self.get_segment(segment_id) else {
                continue;
            };
            for p in samples.windows(2) {
                for q in existing.samples.windows(2) {
                    if Self::line_segments_overlap(p[0], p[1], q[0], q[1]) {
                        return true;
                    }
                }
            }
        }
        false
    }

    pub fn preview_segment_intersections(
        &self,
        a: u32,
        end_pos: [f32; 2],
        curve: Option<CurveType>,
    ) -> Vec<[f32; 2]> {
        let Some(start) = self.get_node(a) else {
            return Vec::new();
        };
        let (samples, sample_dist, _, _) = bake_segment(start.pos, end_pos, &curve);
        self.find_crossings(&samples, &sample_dist)
            .into_iter()
            .map(|crossing| crossing.3)
            .collect()
    }

    fn passes_over(
        &self,
        terrain: &Terrain,
        elevation: ElevationMode,
        total: f32,
        &(new_d, seg_id, existing_d, point): &(f32, u32, f32, [f32; 2]),
    ) -> bool {
        let new_height = match elevation {
            ElevationMode::Follow => terrain.height_at_world(point[0], point[1]),
            ElevationMode::Fixed { a, b } => a + (b - a) * (new_d / total.max(1e-5)),
        };
        let old_height = self.height_at_distance(seg_id, existing_d, terrain);
        (new_height - old_height).abs() >= GRADE_SEPARATION_M
    }

    /// Whether a road at fixed `heights` would join another fixed road above or
    /// below it, leaving a step. Roads that follow the ground ramp to the join.
    pub(crate) fn steps_at_crossing(
        &self,
        from: [f32; 2],
        to: [f32; 2],
        curve: Option<&CurveType>,
        heights: [f32; 2],
        terrain: &Terrain,
    ) -> bool {
        let (samples, sample_dist, _, _) = bake_segment(from, to, &curve.cloned());
        let total = sample_dist.last().copied().unwrap_or(0.0);
        self.find_crossings(&samples, &sample_dist)
            .iter()
            .any(|&(new_d, id, existing_d, _)| {
                let raised = self
                    .get_segment(id)
                    .is_some_and(|s| matches!(s.elevation, ElevationMode::Fixed { .. }));
                let height = heights[0] + (heights[1] - heights[0]) * (new_d / total.max(1e-5));
                let gap = (height - self.height_at_distance(id, existing_d, terrain)).abs();
                raised && (JOIN_STEP_M..GRADE_SEPARATION_M).contains(&gap)
            })
    }

    /// Whether a new road that follows the ground is too short, somewhere, to
    /// climb to a raised road it joins. Its free ends must come down to the
    /// ground, or onto the road they extend.
    pub(crate) fn too_steep_to_join(
        &self,
        from: [f32; 2],
        to: [f32; 2],
        curve: Option<&CurveType>,
        profile: &RoadProfile,
        terrain: &Terrain,
    ) -> bool {
        let (samples, sample_dist, _, _) = bake_segment(from, to, &curve.cloned());
        let total = sample_dist.last().copied().unwrap_or(0.0);
        // Distance along the new road, height, and the flat part around it.
        let mut stops = Vec::new();
        for crossing in self.find_crossings(&samples, &sample_dist) {
            let (new_d, id, existing_d, _) = crossing;
            let Some(segment) = self.get_segment(id) else {
                continue;
            };
            if matches!(segment.elevation, ElevationMode::Fixed { .. })
                && !self.passes_over(terrain, ElevationMode::Follow, total, &crossing)
            {
                // The junction is level out to where its corners end, rounded up
                // to the next height sample.
                let i = sample_dist.partition_point(|&d| d <= new_d).clamp(1, samples.len() - 1);
                let (p, q) = (samples[i - 1], samples[i]);
                let (_, tangent) = self.centerline_at(id, existing_d);
                let (x, y) = (q[0] - p[0], q[1] - p[1]);
                let length = x.hypot(y).max(1e-5);
                let sin = ((x * tangent[1] - y * tangent[0]) / length).abs().max(0.1);
                let cos = ((x * tangent[0] + y * tangent[1]) / length).abs();
                let other = self.get_profile(segment.profile_id).map_or(0.0, |p| p.width);
                let flat = (other + profile.width * cos) * 0.5 / sin + CORNER_RADIUS + SAMPLE_SPACING;
                stops.push((new_d, self.height_at_distance(id, existing_d, terrain), flat));
            }
        }
        if stops.is_empty() {
            return false;
        }
        let (run, height) = self.run_out(from, terrain);
        stops.push((-run, height, 0.0));
        let (run, height) = self.run_out(to, terrain);
        stops.push((total + run, height, 0.0));
        stops.sort_by(|a, b| a.0.total_cmp(&b.0));
        let grade = profile.max_grade().min(FOLLOW_ROAD_MAX_GRADE) + 0.002;
        stops.windows(2).any(|pair| {
            let (a, b) = (pair[0], pair[1]);
            let rise = (b.1 - a.1).abs();
            rise >= JOIN_STEP_M && rise > grade * (b.0 - a.0 - a.2 - b.2).max(0.0)
        })
    }

    /// How far a ramp may run on past the end of a new road, and the height to
    /// reach there: back along ground roads it extends, up to a junction.
    fn run_out(&self, end: [f32; 2], terrain: &Terrain) -> (f32, f32) {
        let ground = |at: [f32; 2]| terrain.natural_height_at(at[0], at[1]);
        let Some(mut node) = self.pick_node(end, 0.5) else {
            return (0.0, ground(end));
        };
        let (mut run, mut previous) = (0.0, None);
        // Bounded, since the roads may form a ring.
        for _ in 0..64 {
            let neighbors = self.neighbors(node);
            for &(_, id) in &neighbors {
                if let Some((a, ElevationMode::Fixed { a: at_a, b: at_b })) =
                    self.get_segment(id).map(|s| (s.a, s.elevation))
                {
                    return (run, if a == node { at_a } else { at_b });
                }
            }
            let onward: Vec<_> = neighbors
                .iter()
                .filter(|(_, id)| Some(*id) != previous)
                .collect();
            let [&(next, id)] = onward[..] else {
                break;
            };
            run += self.get_segment(id).map_or(0.0, |s| s.length);
            (node, previous) = (next, Some(id));
        }
        (run, ground(self.node_pos(node)))
    }

    /// Where a proposed road would join others, leaving out those it passes over.
    pub fn preview_crossings_over(
        &self,
        a: u32,
        end_pos: [f32; 2],
        curve: Option<CurveType>,
        elevation: ElevationMode,
        terrain: &Terrain,
    ) -> Vec<[f32; 2]> {
        let Some(start) = self.get_node(a) else {
            return Vec::new();
        };
        let (samples, sample_dist, _, _) = bake_segment(start.pos, end_pos, &curve);
        let total = sample_dist.last().copied().unwrap_or(0.0);
        self.find_crossings(&samples, &sample_dist)
            .into_iter()
            .filter(|c| !self.passes_over(terrain, elevation, total, c))
            .map(|crossing| crossing.3)
            .collect()
    }

    /// Stage auto-intersection edits on a clone. If any split or segment creation
    /// fails, the original graph remains untouched.
    pub fn add_segment_auto(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        curve: Option<CurveType>,
        elevation: ElevationMode,
    ) -> Result<Vec<u32>, String> {
        self.add_segment_auto_over(a, b, profile_id, curve, elevation, None)
    }

    /// Like `add_segment_auto`, but given the terrain it leaves roads far above
    /// or below the new one unjoined.
    pub fn add_segment_auto_over(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        curve: Option<CurveType>,
        elevation: ElevationMode,
        terrain: Option<&Terrain>,
    ) -> Result<Vec<u32>, String> {
        let mut staged = self.clone();
        let ids =
            staged.add_segment_auto_in_place(a, b, profile_id, curve, elevation, terrain)?;
        *self = staged;
        Ok(ids)
    }

    fn add_segment_auto_in_place(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        curve: Option<CurveType>,
        elevation: ElevationMode,
        terrain: Option<&Terrain>,
    ) -> Result<Vec<u32>, String> {
        if a == b {
            return Err("segment endpoints must differ".into());
        }
        if !self.node_map.contains_key(&a) || !self.node_map.contains_key(&b) {
            return Err(format!("unknown node in segment {}-{}", a, b));
        }
        if self.get_profile(profile_id).is_none() {
            return Err(format!("unknown road profile {}", profile_id));
        }
        if self.segment_between(a, b).is_some() {
            return Err(format!("segment {}-{} already exists", a, b));
        }

        let pa = self.node_pos(a);
        let pb = self.node_pos(b);
        let (samples, sample_dist, _, _) = bake_segment(pa, pb, &curve);
        if self.has_collinear_overlap(&samples) {
            return Err("proposed road overlaps existing road geometry".into());
        }

        let total = sample_dist.last().copied().unwrap_or(0.0);
        let mut crossings = self.find_crossings(&samples, &sample_dist);
        if let Some(terrain) = terrain {
            crossings.retain(|c| !self.passes_over(terrain, elevation, total, c));
        }
        // The part of a fixed slope between two distances along the new road.
        let piece = |from: f32, to: f32| match elevation {
            ElevationMode::Follow => elevation,
            ElevationMode::Fixed { a, b } => {
                let at = |d: f32| a + (b - a) * (d / total.max(1e-5)).clamp(0.0, 1.0);
                ElevationMode::Fixed {
                    a: at(from),
                    b: at(to),
                }
            }
        };
        if crossings.is_empty() {
            let id = self.add_full(a, b, profile_id, elevation, curve)?;
            return Ok(vec![id]);
        }

        let mut waypoints: Vec<(f32, u32)> = Vec::new();
        let mut by_seg: HashMap<u32, Vec<(f32, f32)>> = HashMap::new();
        for (new_d, seg_id, existing_d, _wp) in &crossings {
            by_seg
                .entry(*seg_id)
                .or_default()
                .push((*new_d, *existing_d));
        }
        let mut shared_intersection_nodes: Vec<(f32, u32)> = Vec::new();
        for (seg_id, mut seg_crossings) in by_seg {
            seg_crossings
                .sort_by(|x, y| x.1.partial_cmp(&y.1).unwrap_or(std::cmp::Ordering::Equal));
            let mut current_seg = seg_id;
            let mut offset = 0.0f32;
            let (original_a, original_b) = self
                .get_segment(seg_id)
                .map(|s| (s.a, s.b))
                .unwrap_or((u32::MAX, u32::MAX));
            let original_length = self.get_segment(seg_id).map(|s| s.length).unwrap_or(0.0);
            for (new_d, existing_d) in seg_crossings {
                if existing_d <= 0.5 {
                    shared_intersection_nodes.push((new_d, original_a));
                    waypoints.push((new_d, original_a));
                    continue;
                }
                if existing_d >= original_length - 0.5 {
                    shared_intersection_nodes.push((new_d, original_b));
                    waypoints.push((new_d, original_b));
                    continue;
                }

                let shared_node = shared_intersection_nodes
                    .iter()
                    .find(|(d, _)| (*d - new_d).abs() < 0.05)
                    .map(|(_, node)| *node);
                let relative_d = existing_d - offset;
                let split_node = match shared_node {
                    Some(node) => node,
                    None => {
                        let point = crossings
                            .iter()
                            .find(|(d, sid, _, _)| *sid == seg_id && (*d - new_d).abs() < 0.05)
                            .map(|crossing| crossing.3)
                            .unwrap_or_else(|| self.centerline_at(current_seg, relative_d).0);
                        let node = self.add_node(point);
                        shared_intersection_nodes.push((new_d, node));
                        node
                    }
                };
                let right_seg = self.split_segment_at_node(current_seg, relative_d, split_node)?;
                waypoints.push((new_d, split_node));
                current_seg = right_seg;
                offset = existing_d;
            }
        }

        waypoints.sort_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal));
        // A crossing at a multi-road junction may be reported by more than
        // one existing segment. Keep one waypoint at that position on the
        // proposed road to avoid zero-length new segments.
        waypoints.dedup_by(|a, b| (a.0 - b.0).abs() < 0.05);

        if waypoints.is_empty() {
            let id = self.add_full(a, b, profile_id, elevation, curve)?;
            return Ok(vec![id]);
        }

        let mut seg_ids: Vec<u32> = Vec::new();
        let mut current_node = a;
        let mut current_curve = curve.clone();
        let mut current_start_t = 0.0f32;
        let mut current_d = 0.0f32;

        for (new_d, waypoint_node) in &waypoints {
            let t_orig = arclength_to_param(&sample_dist, *new_d);
            let local_t = if current_start_t < 1.0 - 1e-6 {
                (t_orig - current_start_t) / (1.0 - current_start_t)
            } else {
                0.0
            };
            let p0 = self.node_pos(current_node);
            let (left_curve, right_curve) =
                split_curve(p0, pb, &current_curve, local_t.clamp(0.0, 1.0));
            let seg_id = self.add_full(
                current_node,
                *waypoint_node,
                profile_id,
                piece(current_d, *new_d),
                left_curve,
            )?;
            seg_ids.push(seg_id);
            current_node = *waypoint_node;
            current_curve = right_curve;
            current_start_t = t_orig;
            current_d = *new_d;
        }

        let last = piece(current_d, total);
        let seg_id = self.add_full(current_node, b, profile_id, last, current_curve)?;
        seg_ids.push(seg_id);

        self.rebuild_adjacency();
        Ok(seg_ids)
    }

    fn same_geometry(&self, seg: &RoadSegment, curve: &Option<CurveType>) -> bool {
        match (&seg.curve, curve) {
            (None, None) => true,
            (
                Some(CurveType::CubicBezier {
                    ctrl_a: a1,
                    ctrl_b: b1,
                }),
                Some(CurveType::CubicBezier {
                    ctrl_a: a2,
                    ctrl_b: b2,
                }),
            ) => {
                (a1[0] - a2[0]).abs() < 1e-3
                    && (a1[1] - a2[1]).abs() < 1e-3
                    && (b1[0] - b2[0]).abs() < 1e-3
                    && (b1[1] - b2[1]).abs() < 1e-3
            }
            (
                Some(CurveType::QuadraticBezier { ctrl: c1 }),
                Some(CurveType::QuadraticBezier { ctrl: c2 }),
            ) => (c1[0] - c2[0]).abs() < 1e-3 && (c1[1] - c2[1]).abs() < 1e-3,
            (
                Some(CurveType::CircularArc { sweep_angle: a }),
                Some(CurveType::CircularArc { sweep_angle: b }),
            ) => (a - b).abs() < 1e-4,
            _ => false,
        }
    }

    pub fn segment_between_with_geometry(
        &self,
        a: u32,
        b: u32,
        curve: &Option<CurveType>,
    ) -> Option<u32> {
        let idx = *self.node_map.get(&a)?;
        self.adjacency.get(idx)?.iter().copied().find(|&s| {
            let Some(seg) = self.get_segment(s) else {
                return false;
            };
            let endpoints_match = (seg.a == a && seg.b == b) || (seg.a == b && seg.b == a);
            if !endpoints_match {
                return false;
            }
            self.same_geometry(seg, curve)
        })
    }
}

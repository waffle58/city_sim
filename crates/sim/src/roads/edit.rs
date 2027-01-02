//! Adding, deleting, moving and dragging roads.

use super::*;

impl Roads {
    // ---- Add ----

    pub fn add_segment(&mut self, a: u32, b: u32, profile_id: u32) -> Result<u32, String> {
        crate::profile_scope!("Rust/roads.add_segment");
        self.add_full(a, b, profile_id, ElevationMode::Follow, None)
    }

    pub fn add_curved_segment(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        ctrl_a: [f32; 2],
        ctrl_b: [f32; 2],
    ) -> Result<u32, String> {
        self.add_full(
            a,
            b,
            profile_id,
            ElevationMode::Follow,
            Some(CurveType::CubicBezier { ctrl_a, ctrl_b }),
        )
    }

    pub fn add_quadratic_segment(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        ctrl: [f32; 2],
    ) -> Result<u32, String> {
        self.add_full(
            a,
            b,
            profile_id,
            ElevationMode::Follow,
            Some(CurveType::QuadraticBezier { ctrl }),
        )
    }

    pub fn circular_arc_curve(
        start: [f32; 2],
        end: [f32; 2],
        through: [f32; 2],
    ) -> Option<CurveType> {
        arc_sweep_through(start, end, through)
            .map(|sweep_angle| CurveType::CircularArc { sweep_angle })
    }

    pub fn sample_circular_arc(
        start: [f32; 2],
        end: [f32; 2],
        through: [f32; 2],
        steps: usize,
    ) -> Option<Vec<[f32; 2]>> {
        let curve = Some(Self::circular_arc_curve(start, end, through)?);
        let steps = steps.max(2);
        Some(
            (0..=steps)
                .map(|i| curve_position(start, end, &curve, i as f32 / steps as f32))
                .collect(),
        )
    }

    pub fn add_arc_segment(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        through: [f32; 2],
    ) -> Result<u32, String> {
        if a == b {
            return Err("segment endpoints must differ".into());
        }
        let start = self.node_pos(a);
        let end = self.node_pos(b);
        let curve = Self::circular_arc_curve(start, end, through)
            .ok_or_else(|| "arc control point must form a non-degenerate circle".to_string())?;
        self.add_full(a, b, profile_id, ElevationMode::Follow, Some(curve))
    }

    pub fn add_segment_with_elevation(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        elevation: ElevationMode,
    ) -> Result<u32, String> {
        self.add_full(a, b, profile_id, elevation, None)
    }

    pub fn add_curved_segment_with_elevation(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        ctrl_a: [f32; 2],
        ctrl_b: [f32; 2],
        elevation: ElevationMode,
    ) -> Result<u32, String> {
        self.add_full(
            a,
            b,
            profile_id,
            elevation,
            Some(CurveType::CubicBezier { ctrl_a, ctrl_b }),
        )
    }

    pub fn add_quadratic_segment_with_elevation(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        ctrl: [f32; 2],
        elevation: ElevationMode,
    ) -> Result<u32, String> {
        self.add_full(
            a,
            b,
            profile_id,
            elevation,
            Some(CurveType::QuadraticBezier { ctrl }),
        )
    }

    pub(super) fn add_full(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        elevation: ElevationMode,
        curve: Option<CurveType>,
    ) -> Result<u32, String> {
        if a == b {
            return Err("segment endpoints must differ".into());
        }
        if !self.node_map.contains_key(&a) || !self.node_map.contains_key(&b) {
            return Err(format!("unknown node in segment {}-{}", a, b));
        }
        if self.get_profile(profile_id).is_none() {
            return Err(format!("unknown road profile {}", profile_id));
        }
        if self.segment_between_with_geometry(a, b, &curve).is_some() {
            return Err(format!("segment {}-{} already exists", a, b));
        }
        let pa = self.node_pos(a);
        let pb = self.node_pos(b);
        let (samples, sample_dist, sample_tangents, length) = bake_segment(pa, pb, &curve);

        let id = self.next_segment_id;
        self.next_segment_id = id.checked_add(1).expect("road segment ID space exhausted");
        let idx = self.segments.len();
        self.segments.push(RoadSegment {
            id,
            a,
            b,
            profile_id,
            elevation,
            curve,
            length,
            samples: Arc::new(samples),
            sample_dist: Arc::new(sample_dist),
            sample_tangents: Arc::new(sample_tangents),
        });
        if let Some(&aidx) = self.node_map.get(&a) {
            self.adjacency[aidx].push(id);
        }
        if let Some(&bidx) = self.node_map.get(&b) {
            self.adjacency[bidx].push(id);
        }
        self.seg_map.insert(id, idx);
        self.revision += 1;
        self.geometry_revision += 1;
        Ok(id)
    }

    pub fn segment_between(&self, a: u32, b: u32) -> Option<u32> {
        let idx = *self.node_map.get(&a)?;
        self.adjacency.get(idx)?.iter().copied().find(|&s| {
            if let Some(seg) = self.get_segment(s) {
                (seg.a == a && seg.b == b) || (seg.a == b && seg.b == a)
            } else {
                false
            }
        })
    }

    pub fn neighbors(&self, node: u32) -> Vec<(u32, u32)> {
        let Some(&idx) = self.node_map.get(&node) else {
            return Vec::new();
        };
        let Some(list) = self.adjacency.get(idx) else {
            return Vec::new();
        };
        list.iter()
            .filter_map(|&s| {
                let seg = self.get_segment(s)?;
                let other = if seg.a == node { seg.b } else { seg.a };
                Some((other, s))
            })
            .collect()
    }

    // ---- Delete / move / drag ----

    fn cleanup_orphans(&mut self) {
        let mut new_nodes = Vec::with_capacity(self.nodes.len());
        let mut new_adjacency = Vec::with_capacity(self.nodes.len());
        for (i, node) in self.nodes.iter().enumerate() {
            if !self.adjacency[i].is_empty() {
                new_nodes.push(*node);
                new_adjacency.push(self.adjacency[i].clone());
            }
        }
        self.nodes = new_nodes;
        self.adjacency = new_adjacency;
        self.rebuild_node_map();
    }

    /// Delete a single segment. Orphan endpoints (degree 0 after removal) are
    /// automatically cleaned up. Returns true if the segment existed.
    pub fn delete_segment(&mut self, seg_id: u32) -> bool {
        crate::profile_scope!("Rust/roads.delete_segment");
        let Some(&idx) = self.seg_map.get(&seg_id) else {
            return false;
        };
        let seg = self.segments.remove(idx);
        self.rebuild_seg_map();
        if let Some(&aidx) = self.node_map.get(&seg.a) {
            self.adjacency[aidx].retain(|&s| s != seg_id);
        }
        if let Some(&bidx) = self.node_map.get(&seg.b) {
            self.adjacency[bidx].retain(|&s| s != seg_id);
        }
        self.cleanup_orphans();
        self.revision += 1;
        self.geometry_revision += 1;
        true
    }

    /// Delete a node and cascade-delete every attached segment. Orphan
    /// neighbors from the cascade also get cleaned up.
    pub fn delete_node(&mut self, node_id: u32) -> bool {
        let Some(&idx) = self.node_map.get(&node_id) else {
            return false;
        };
        let attached: Vec<u32> = self.adjacency[idx].clone();
        for seg_id in attached {
            self.delete_segment(seg_id);
        }
        // After cascade, node_id should be orphan-cleaned already
        if !self.node_map.contains_key(&node_id) {
            return true;
        }
        // Defensive: not cleaned up (shouldn't happen)
        if let Some(&idx) = self.node_map.get(&node_id) {
            self.nodes.remove(idx);
            self.adjacency.remove(idx);
            self.rebuild_node_map();
        }
        self.revision += 1;
        true
    }

    /// Move one or more nodes atomically. Control points near a moved node
    /// translate with it (cubic: ctrl_a for a-endpoint, ctrl_b for b-endpoint;
    /// quadratic: full translation when one endpoint moves, average when both).
    pub fn move_nodes(&mut self, moves: &[(u32, [f32; 2])]) -> u32 {
        crate::profile_scope!("Rust/roads.move_nodes");
        let mut deltas: HashMap<u32, [f32; 2]> = HashMap::new();
        let mut moved_count = 0u32;
        for &(id, new_pos) in moves {
            if let Some(&idx) = self.node_map.get(&id) {
                let old = self.nodes[idx].pos;
                deltas.insert(id, [new_pos[0] - old[0], new_pos[1] - old[1]]);
                self.nodes[idx].pos = new_pos;
                moved_count += 1;
            }
        }
        if moved_count == 0 {
            return 0;
        }
        let mut touched = Vec::new();
        for (index, seg) in self.segments.iter_mut().enumerate() {
            let da = deltas.get(&seg.a).copied();
            let db = deltas.get(&seg.b).copied();
            if da.is_some() || db.is_some() {
                touched.push(index);
            }
            match &mut seg.curve {
                Some(CurveType::CubicBezier { ctrl_a, ctrl_b }) => {
                    if let Some(d) = da {
                        ctrl_a[0] += d[0];
                        ctrl_a[1] += d[1];
                    }
                    if let Some(d) = db {
                        ctrl_b[0] += d[0];
                        ctrl_b[1] += d[1];
                    }
                }
                Some(CurveType::QuadraticBezier { ctrl }) => match (da, db) {
                    (Some(da), Some(db)) => {
                        ctrl[0] += (da[0] + db[0]) * 0.5;
                        ctrl[1] += (da[1] + db[1]) * 0.5;
                    }
                    (Some(d), None) => {
                        ctrl[0] += d[0];
                        ctrl[1] += d[1];
                    }
                    (None, Some(d)) => {
                        ctrl[0] += d[0];
                        ctrl[1] += d[1];
                    }
                    (None, None) => {}
                },
                _ => {}
            }
        }
        // Only roads on a moved node change shape.
        for index in touched {
            self.rebake(index);
        }
        self.revision += 1;
        self.geometry_revision += 1;
        moved_count
    }

    pub fn move_node(&mut self, node_id: u32, new_pos: [f32; 2]) -> bool {
        self.move_nodes(&[(node_id, new_pos)]) > 0
    }

    pub fn segment_curve_controls(&self, seg_id: u32) -> Vec<[f32; 2]> {
        let Some(segment) = self.get_segment(seg_id) else {
            return Vec::new();
        };
        let start = self.node_pos(segment.a);
        let end = self.node_pos(segment.b);
        match &segment.curve {
            Some(CurveType::QuadraticBezier { ctrl }) => vec![*ctrl],
            Some(CurveType::CubicBezier { ctrl_a, ctrl_b }) => vec![*ctrl_a, *ctrl_b],
            Some(curve @ CurveType::CircularArc { .. }) => {
                vec![curve_position(start, end, &Some((*curve).clone()), 0.5)]
            }
            None => Vec::new(),
        }
    }

    pub fn set_segment_curve_control(
        &mut self,
        seg_id: u32,
        control_index: usize,
        position: [f32; 2],
    ) -> bool {
        let Some(segment) = self.get_segment(seg_id) else {
            return false;
        };
        let (start, end, curve) = (
            self.node_pos(segment.a),
            self.node_pos(segment.b),
            segment.curve.clone(),
        );
        let updated = match curve {
            Some(CurveType::QuadraticBezier { .. }) if control_index == 0 => {
                Some(CurveType::QuadraticBezier { ctrl: position })
            }
            Some(CurveType::CubicBezier { ctrl_a, ctrl_b }) => match control_index {
                0 => Some(CurveType::CubicBezier {
                    ctrl_a: position,
                    ctrl_b,
                }),
                1 => Some(CurveType::CubicBezier {
                    ctrl_a,
                    ctrl_b: position,
                }),
                _ => None,
            },
            Some(CurveType::CircularArc { .. }) if control_index == 0 => {
                Self::circular_arc_curve(start, end, position)
            }
            _ => None,
        };
        let Some(updated) = updated else {
            return false;
        };
        if let Some(segment) = self.get_segment_mut(seg_id) {
            segment.curve = Some(updated);
        } else {
            return false;
        }
        self.rebake_one(seg_id);
        self.revision += 1;
        self.geometry_revision += 1;
        true
    }

    /// Bend a segment at parameter `t0` so the grabbed point follows `new_pos`.
    /// The simple click-and-drag editor uses a single quadratic control point.
    /// Repeated calls solve from the fixed endpoints, avoiding cumulative drift.
    pub fn drag_straight_segment_to(&mut self, seg_id: u32, t0: f32, new_pos: [f32; 2]) -> bool {
        let Some(seg) = self.get_segment(seg_id) else {
            return false;
        };
        let (a_id, b_id) = (seg.a, seg.b);
        let pa = self.node_pos(a_id);
        let pb = self.node_pos(b_id);

        // Keep the handle away from the endpoints, where solving for the
        // quadratic control point becomes numerically unstable.
        let t = t0.clamp(0.15, 0.85);
        let mt = 1.0 - t;
        let denom = 2.0 * mt * t;
        if denom.abs() < 1e-6 {
            return false;
        }

        let ctrl = [
            (new_pos[0] - mt * mt * pa[0] - t * t * pb[0]) / denom,
            (new_pos[1] - mt * mt * pa[1] - t * t * pb[1]) / denom,
        ];

        if let Some(seg_mut) = self.get_segment_mut(seg_id) {
            seg_mut.curve = Some(CurveType::QuadraticBezier { ctrl });
        }
        self.rebake_one(seg_id);
        self.revision += 1;
        self.geometry_revision += 1;
        true
    }

    fn rebake_one(&mut self, seg_id: u32) {
        let (pa, pb, curve) = {
            let Some(seg) = self.get_segment(seg_id) else {
                return;
            };
            (
                self.node_pos(seg.a),
                self.node_pos(seg.b),
                seg.curve.clone(),
            )
        };
        let (samples, sample_dist, sample_tangents, length) = bake_segment(pa, pb, &curve);
        if let Some(seg_mut) = self.get_segment_mut(seg_id) {
            seg_mut.samples = Arc::new(samples);
            seg_mut.sample_dist = Arc::new(sample_dist);
            seg_mut.sample_tangents = Arc::new(sample_tangents);
            seg_mut.length = length;
        }
    }
}

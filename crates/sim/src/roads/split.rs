//! Splitting segments, undoing splits and removing orphan nodes.

use super::*;

impl Roads {
    pub fn split_segment(&mut self, seg_id: u32, d: f32) -> Result<(u32, u32), String> {
        let seg = self
            .get_segment(seg_id)
            .ok_or_else(|| format!("unknown segment {}", seg_id))?;
        if d <= 0.01 || d >= seg.length - 0.01 {
            return Err(format!(
                "split point too close to endpoint (d={}, len={})",
                d, seg.length
            ));
        }
        let curve = seg.curve.clone();
        let (split_pos, _) = self.centerline_at(seg_id, d);
        let new_node = self.add_node(split_pos);
        let new_seg_id = self.split_segment_at_node(seg_id, d, new_node)?;
        self.split_records.push(SplitRecord {
            node: new_node,
            seg: seg_id,
            new_seg: new_seg_id,
            curve,
        });
        Ok((new_node, new_seg_id))
    }

    /// Rejoin the two halves of a split, provided nothing else has touched them.
    fn undo_split(&mut self, node_id: u32) -> bool {
        let Some(record) = self.split_records.iter().rfind(|r| r.node == node_id) else {
            return false;
        };
        let record = record.clone();
        let Some(node_idx) = self.node_map.get(&node_id).copied() else {
            return false;
        };
        let attached = &self.adjacency[node_idx];
        if attached.len() != 2
            || !attached.contains(&record.seg)
            || !attached.contains(&record.new_seg)
        {
            return false;
        }
        let (Some(first), Some(second)) = (
            self.get_segment(record.seg),
            self.get_segment(record.new_seg),
        ) else {
            return false;
        };
        if first.b != node_id || second.a != node_id || first.profile_id != second.profile_id {
            return false;
        }
        let end = second.b;
        let second_elevation = second.elevation;
        if let Some(first) = self.get_segment_mut(record.seg) {
            first.b = end;
            first.curve = record.curve;
            if let (ElevationMode::Fixed { a, .. }, ElevationMode::Fixed { b, .. }) =
                (first.elevation, second_elevation)
            {
                first.elevation = ElevationMode::Fixed { a, b };
            }
        }
        self.segments.retain(|segment| segment.id != record.new_seg);
        self.nodes.remove(node_idx);
        self.rebuild_adjacency();
        self.revision += 1;
        self.geometry_revision += 1;
        true
    }

    /// Undo nodes created by an abandoned road placement, newest first.
    pub fn cancel_nodes(&mut self, node_ids: &[u32]) -> u32 {
        let mut removed = 0;
        for &id in node_ids.iter().rev() {
            if self.undo_split(id) {
                removed += 1;
            } else {
                removed += self.remove_orphan_nodes(&[id]);
            }
        }
        self.split_records.retain(|r| !node_ids.contains(&r.node));
        removed
    }

    /// Remove every node that has no road attached.
    pub fn prune_orphan_nodes(&mut self) -> u32 {
        let orphans: Vec<u32> = self
            .nodes
            .iter()
            .zip(&self.adjacency)
            .filter(|(_, adjacency)| adjacency.is_empty())
            .map(|(node, _)| node.id)
            .collect();
        self.remove_orphan_nodes(&orphans)
    }

    /// Split a segment so the new connection uses an already-created graph node.
    /// This lets several roads meeting at one geometric crossing share topology.
    pub(super) fn split_segment_at_node(
        &mut self,
        seg_id: u32,
        d: f32,
        split_node: u32,
    ) -> Result<u32, String> {
        let seg = self
            .get_segment(seg_id)
            .ok_or_else(|| format!("unknown segment {}", seg_id))?
            .clone();
        if d <= 0.01 || d >= seg.length - 0.01 {
            return Err(format!(
                "split point too close to endpoint (d={}, len={})",
                d, seg.length
            ));
        }
        let split_pos = self.node_pos(split_node);
        let (expected_pos, _) = self.centerline_at(seg_id, d);
        let dx = split_pos[0] - expected_pos[0];
        let dy = split_pos[1] - expected_pos[1];
        if dx * dx + dy * dy > 0.05 * 0.05 {
            return Err("shared intersection node is not on segment".into());
        }

        let pa = self.node_pos(seg.a);
        let pb = self.node_pos(seg.b);
        let t = arclength_to_param(&seg.sample_dist, d);
        let (curve_a, curve_b) = split_curve(pa, pb, &seg.curve, t);
        let old_b = seg.b;
        let old_profile_id = seg.profile_id;
        // Each half keeps its part of a fixed slope.
        let (old_elevation, first_elevation) =
            split_heights(seg.elevation, d / seg.length.max(1e-5));

        if let Some(seg_mut) = self.get_segment_mut(seg_id) {
            seg_mut.b = split_node;
            seg_mut.curve = curve_a;
            seg_mut.elevation = first_elevation;
        }

        let new_seg_id = match curve_b {
            None => {
                self.add_segment_with_elevation(split_node, old_b, old_profile_id, old_elevation)?
            }
            Some(CurveType::CubicBezier { ctrl_a, ctrl_b }) => self
                .add_curved_segment_with_elevation(
                    split_node,
                    old_b,
                    old_profile_id,
                    ctrl_a,
                    ctrl_b,
                    old_elevation,
                )?,
            Some(CurveType::QuadraticBezier { ctrl }) => self
                .add_quadratic_segment_with_elevation(
                    split_node,
                    old_b,
                    old_profile_id,
                    ctrl,
                    old_elevation,
                )?,
            Some(curve @ CurveType::CircularArc { .. }) => self.add_full(
                split_node,
                old_b,
                old_profile_id,
                old_elevation,
                Some(curve),
            )?,
        };
        self.rebuild_adjacency();
        Ok(new_seg_id)
    }

    pub(super) fn line_segment_intersection(
        p1: [f32; 2],
        p2: [f32; 2],
        q1: [f32; 2],
        q2: [f32; 2],
    ) -> Option<(f32, f32, [f32; 2])> {
        let px = p2[0] - p1[0];
        let py = p2[1] - p1[1];
        let qx = q2[0] - q1[0];
        let qy = q2[1] - q1[1];
        // Use f64 for the determinant and parameters: shallow-angle crossings
        // can have a very small determinant in world units, and f32 rounding
        // otherwise makes the result depend on segment scale.
        let px64 = px as f64;
        let py64 = py as f64;
        let qx64 = qx as f64;
        let qy64 = qy as f64;
        let det = px64 * qy64 - py64 * qx64;
        if det.abs() <= 1e-12 {
            return None;
        }
        let ox = (q1[0] - p1[0]) as f64;
        let oy = (q1[1] - p1[1]) as f64;
        let t = (ox * qy64 - oy * qx64) / det;
        let u = (ox * py64 - oy * px64) / det;
        const PARAM_EPS: f64 = 1e-7;
        if t < -PARAM_EPS || t > 1.0 + PARAM_EPS || u < -PARAM_EPS || u > 1.0 + PARAM_EPS {
            return None;
        }
        let t = t.clamp(0.0, 1.0) as f32;
        let u = u.clamp(0.0, 1.0) as f32;
        Some((t, u, [p1[0] + px * t, p1[1] + py * t]))
    }

    pub fn remove_orphan_nodes(&mut self, node_ids: &[u32]) -> u32 {
        let requested: std::collections::HashSet<u32> = node_ids.iter().copied().collect();
        if requested.is_empty() {
            return 0;
        }
        let mut kept_nodes = Vec::with_capacity(self.nodes.len());
        let mut kept_adjacency = Vec::with_capacity(self.adjacency.len());
        let mut removed = 0;
        for (node, adjacency) in self.nodes.iter().zip(&self.adjacency) {
            if requested.contains(&node.id) && adjacency.is_empty() {
                removed += 1;
            } else {
                kept_nodes.push(*node);
                kept_adjacency.push(adjacency.clone());
            }
        }
        if removed > 0 {
            self.nodes = kept_nodes;
            self.adjacency = kept_adjacency;
            self.rebuild_node_map();
            self.revision += 1;
        }
        removed
    }
}

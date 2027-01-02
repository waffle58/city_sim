//! Road edits that keep the terrain and citizen routes in step.

use super::*;

impl Sim {
    pub fn sync_roads_terrain(&mut self) {
        self.road_grader.sync(&self.roads, &mut self.terrain);
    }

    /// Whether a road shapes the ground within `radius` of a spot, so that
    /// digging there leaves a dam under it: a paved map road, or a city road
    /// that is not on a raised or sunk line of its own.
    pub fn road_holds_ground(&self, at: [f32; 2], radius: f32) -> bool {
        // The widest road's half width, to find roads by their centreline.
        const REACH: f32 = 40.0;
        let reach = radius + REACH;
        self.terrain.paved_map_road_near(at, radius)
            || self
                .roads
                .segment_ids_in_aabb(at.map(|v| v - reach), at.map(|v| v + reach))
                .into_iter()
                .any(|id| {
                    let Some(segment) = self.roads.get_segment(id) else { return false };
                    let Some(profile) = self.roads.get_profile(segment.profile_id) else { return false };
                    let half = [0, 1].map(|side| profile.cross_section_on(side).sidewalk_outer.abs());
                    let centre = self.roads.centerline_at(id, self.roads.distance_along(id, at)).0;
                    matches!(segment.elevation, crate::roads::ElevationMode::Follow)
                        && (centre[0] - at[0]).hypot(centre[1] - at[1]) <= radius + half[0].max(half[1])
                })
    }

    /// Add a road node at sim position `pos`. Returns the new node id (== index).
    /// Cheap; no sync needed since nodes alone change no terrain.
    fn invalidate_road_routes(&mut self) {
        for route in &mut self.civ_route {
            *route = CivRoute::default();
        }
    }

    pub fn update_road_profile(
        &mut self,
        id: u32,
        profile: crate::roads::RoadProfile,
    ) -> Result<(), String> {
        self.roads.update_profile(id, profile)?;
        self.invalidate_road_routes();
        self.sync_roads_terrain();
        Ok(())
    }

    pub fn set_road_segment_profile(&mut self, segment_id: u32, profile_id: u32) -> bool {
        let changed = self.roads.set_segment_profile(segment_id, profile_id);
        if changed {
            self.invalidate_road_routes();
            self.sync_roads_terrain();
        }
        changed
    }

    /// The road graph as it is now, for undo.
    pub fn snapshot_roads(&self) -> RoadSnapshot {
        RoadSnapshot(self.roads.clone())
    }

    /// Put the road graph back. Road types made since the snapshot are kept.
    pub fn restore_roads(&mut self, snapshot: &RoadSnapshot) {
        self.roads.restore(&snapshot.0);
        for r in &mut self.civ_route {
            *r = CivRoute::default();
        }
        self.sync_roads_terrain();
    }

    pub fn add_road_node(&mut self, pos: [f32; 2]) -> u32 {
        self.roads.add_node(pos)
    }

    /// Abandon a road placement: rejoin roads it split and drop unused nodes.
    pub fn cancel_road_nodes(&mut self, node_ids: &[u32]) -> u32 {
        let geometry_revision = self.roads.geometry_revision;
        let removed = self.roads.cancel_nodes(node_ids);
        if self.roads.geometry_revision != geometry_revision {
            for r in &mut self.civ_route {
                *r = CivRoute::default();
            }
            self.sync_roads_terrain();
        }
        removed
    }

    /// Add a straight road segment between two existing nodes.
    /// Calls `sync_roads_terrain` so Follow roads carve their terrain corridor.
    pub fn add_road_segment(&mut self, a: u32, b: u32, profile_id: u32) -> Result<u32, String> {
        let id = self.roads.add_segment(a, b, profile_id)?;
        self.sync_roads_terrain();
        Ok(id)
    }
    pub fn add_road_segment_auto(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
    ) -> Result<Vec<u32>, String> {
        let ids = self.roads.add_segment_auto_over(
            a,
            b,
            profile_id,
            None,
            crate::roads::ElevationMode::Follow, Some(&self.terrain),
        )?;
        self.sync_roads_terrain();
        Ok(ids)
    }

    /// A road at fixed heights (metres): a bridge or a raised road.
    pub fn add_elevated_road(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        curve: Option<crate::roads::CurveType>,
        heights: [f32; 2],
    ) -> Result<Vec<u32>, String> {
        let position = |id| self.roads.nodes.iter().find(|n| n.id == id).map(|n| n.pos);
        // The road graph reports unknown node ids itself.
        if let (Some(from), Some(to)) = (position(a), position(b)) {
            if let Some(reason) =
                self.road_refusal(from, to, profile_id, curve.as_ref(), Some(heights))
            {
                return Err(reason);
            }
        }
        let elevation = crate::roads::ElevationMode::Fixed {
            a: heights[0],
            b: heights[1],
        };
        let terrain = Some(&self.terrain);
        let ids = self
            .roads
            .add_segment_auto_over(a, b, profile_id, curve, elevation, terrain)?;
        self.sync_roads_terrain();
        Ok(ids)
    }

    /// Why the player may not build this road, if they may not. `heights` is
    /// `None` for a road that follows the ground. Default and map roads are
    /// not drawn by the player and skip this.
    pub fn road_refusal(
        &self,
        from: [f32; 2],
        to: [f32; 2],
        profile_id: u32,
        curve: Option<&crate::roads::CurveType>,
        heights: Option<[f32; 2]>,
    ) -> Option<String> {
        let profile = self.roads.get_profile(profile_id)?;
        if let Some(heights) = heights {
            if !heights.iter().all(|height| height.is_finite()) {
                return Some("The road has no valid height".into());
            }
            let length = crate::roads::path_length(from, to, curve);
            if (heights[1] - heights[0]).abs() > (profile.max_grade() + 0.002) * length {
                return Some(format!(
                    "Too steep for {}: {:.0} % at most",
                    profile.name,
                    profile.max_grade() * 100.0
                ));
            }
            if self.roads.steps_at_crossing(from, to, curve, heights, &self.terrain) {
                return Some(
                    "Too close to the raised road it crosses: raise the road to pass over, or end it there to join"
                        .into(),
                );
            }
        } else if self.roads.too_steep_to_join(from, to, curve, profile, &self.terrain) {
            return Some(
                "Too steep to reach the raised road: give the road a longer run, or raise it to pass over"
                    .into(),
            );
        }
        self.roads
            .undercuts(from, to, profile, curve, heights, &self.terrain)
            .then(|| "Cannot pass under a road: build the lower road first, then bridge over it".into())
    }

    pub fn add_road_segment_curved_auto(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        ctrl_a: [f32; 2],
        ctrl_b: [f32; 2],
    ) -> Result<Vec<u32>, String> {
        let ids = self.roads.add_segment_auto_over(
            a,
            b,
            profile_id,
            Some(crate::roads::CurveType::CubicBezier { ctrl_a, ctrl_b }),
            crate::roads::ElevationMode::Follow, Some(&self.terrain),
        )?;
        self.sync_roads_terrain();
        Ok(ids)
    }

    pub fn add_road_segment_quadratic_auto(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        ctrl: [f32; 2],
    ) -> Result<Vec<u32>, String> {
        let ids = self.roads.add_segment_auto_over(
            a,
            b,
            profile_id,
            Some(crate::roads::CurveType::QuadraticBezier { ctrl }),
            crate::roads::ElevationMode::Follow, Some(&self.terrain),
        )?;
        self.sync_roads_terrain();
        Ok(ids)
    }
    pub fn add_road_segment_arc_auto(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        through: [f32; 2],
    ) -> Result<Vec<u32>, String> {
        let start = self
            .roads
            .get_node(a)
            .ok_or_else(|| format!("unknown node {}", a))?
            .pos;
        let end = self
            .roads
            .get_node(b)
            .ok_or_else(|| format!("unknown node {}", b))?
            .pos;
        let curve = crate::roads::Roads::circular_arc_curve(start, end, through)
            .ok_or_else(|| "arc control point must form a non-degenerate circle".to_string())?;
        let ids = self.roads.add_segment_auto_over(
            a,
            b,
            profile_id,
            Some(curve),
            crate::roads::ElevationMode::Follow, Some(&self.terrain),
        )?;
        self.sync_roads_terrain();
        Ok(ids)
    }
    /// Add a cubic-Bézier curved segment. Same sync contract as `add_road_segment`.
    pub fn add_road_segment_curved(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        ctrl_a: [f32; 2],
        ctrl_b: [f32; 2],
    ) -> Result<u32, String> {
        let id = self
            .roads
            .add_curved_segment(a, b, profile_id, ctrl_a, ctrl_b)?;
        self.sync_roads_terrain();
        Ok(id)
    }
    pub fn split_road_segment(&mut self, seg_id: u32, d: f32) -> Option<u32> {
        match self.roads.split_segment(seg_id, d) {
            Ok((new_node, _new_seg)) => {
                // Route invalidation: existing routes reference the old segment
                // as a direct edge between two nodes. After split, that edge
                // doesn't exist. Clear routes so citizens recompute on next arrival.
                for r in &mut self.civ_route {
                    *r = CivRoute::default();
                }
                self.sync_roads_terrain();
                Some(new_node)
            }
            Err(_) => None,
        }
    }
    pub(super) fn nearest_road_node(&self, pos: [f32; 2]) -> Option<u32> {
        if self.roads.nodes.is_empty() {
            return None;
        }
        let mut best = None;
        let mut best_sq = f32::MAX;
        for node in &self.roads.nodes {
            let dx = node.pos[0] - pos[0];
            let dy = node.pos[1] - pos[1];
            let sq = dx * dx + dy * dy;
            if sq < best_sq {
                best_sq = sq;
                best = Some(node.id);
            }
        }
        best
    }
    pub fn add_road_segment_quadratic(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        ctrl: [f32; 2],
    ) -> Result<u32, String> {
        let id = self.roads.add_quadratic_segment(a, b, profile_id, ctrl)?;
        self.sync_roads_terrain();
        Ok(id)
    }
    pub fn add_road_segment_arc(
        &mut self,
        a: u32,
        b: u32,
        profile_id: u32,
        through: [f32; 2],
    ) -> Result<u32, String> {
        let id = self.roads.add_arc_segment(a, b, profile_id, through)?;
        self.sync_roads_terrain();
        Ok(id)
    }
    pub fn delete_road_segment(&mut self, seg_id: u32) -> bool {
        if !self.roads.delete_segment(seg_id) {
            return false;
        }
        for r in &mut self.civ_route {
            *r = CivRoute::default();
        }
        self.sync_roads_terrain();
        true
    }

    pub fn delete_road_node(&mut self, node_id: u32) -> bool {
        if !self.roads.delete_node(node_id) {
            return false;
        }
        for r in &mut self.civ_route {
            *r = CivRoute::default();
        }
        self.sync_roads_terrain();
        true
    }

    pub fn move_road_node(&mut self, node_id: u32, new_pos: [f32; 2]) -> bool {
        if !self.roads.move_node(node_id, new_pos) {
            return false;
        }
        for r in &mut self.civ_route {
            *r = CivRoute::default();
        }
        self.sync_roads_terrain();
        true
    }

    pub fn move_road_nodes(&mut self, moves: &[(u32, [f32; 2])]) -> u32 {
        let n = self.roads.move_nodes(moves);
        if n > 0 {
            for r in &mut self.civ_route {
                *r = CivRoute::default();
            }
            self.sync_roads_terrain();
        }
        n
    }

    pub fn drag_road_segment_to(&mut self, seg_id: u32, t0: f32, new_pos: [f32; 2]) -> bool {
        if !self.roads.drag_straight_segment_to(seg_id, t0, new_pos) {
            return false;
        }
        for r in &mut self.civ_route {
            *r = CivRoute::default();
        }
        self.sync_roads_terrain();
        true
    }

    pub fn set_road_segment_curve_control(
        &mut self,
        seg_id: u32,
        control_index: usize,
        position: [f32; 2],
    ) -> bool {
        if !self
            .roads
            .set_segment_curve_control(seg_id, control_index, position)
        {
            return false;
        }
        for route in &mut self.civ_route {
            *route = CivRoute::default();
        }
        self.sync_roads_terrain();
        true
    }

    pub fn split_road_segment_at_pos(&mut self, pos: [f32; 2], radius: f32) -> Option<(u32, u32)> {
        let (seg_id, d, _) = self.roads.closest_segment(pos, radius)?;
        let result = self.roads.split_segment(seg_id, d).ok()?;
        for r in &mut self.civ_route {
            *r = CivRoute::default();
        }
        self.sync_roads_terrain();
        Some(result)
    }
    /// Spawn a citizen at a specific road node's position. Returns the new civ's id.
    pub fn spawn_civ_at_node(&mut self, node_id: u32, is_native: bool) -> Option<CitizenId> {
        // Road node IDs are persistent identifiers, not positions in the nodes vector.
        let pos = self.roads.get_node(node_id)?.pos;
        let id = self.spawn_civ(is_native)?;
        let idx = self.civ_ids.len() - 1;
        self.civ_pos[idx] = pos;
        self.civ_target[idx] = pos;
        Some(id)
    }
}

//! Positions, heights, lanes, sidewalks and tangents along a segment.

use super::*;

#[derive(Clone, Debug)]
pub(super) struct FollowHeightProfile {
    pub(super) step: f32,
    pub(super) heights: Vec<f32>,
}

#[derive(Debug, Default)]
pub(super) struct FollowHeightCache {
    terrain_key: Option<(u32, u32, usize, u32, u32, u32, u32, u32)>,
    pub(super) profiles: HashMap<u32, FollowHeightProfile>,
}

fn interpolate_follow_profile(profile: &FollowHeightProfile, distance: f32) -> f32 {
    let last = profile.heights.len() - 1;
    let sample = (distance / profile.step).clamp(0.0, last as f32);
    let lower = (sample.floor() as usize).min(last.saturating_sub(1));
    let fraction = sample - lower as f32;
    let a = profile.heights[lower];
    let b = profile.heights[(lower + 1).min(last)];
    a + (b - a) * fraction
}

impl Roads {
    // ---- Centerline / geometry queries (all now map-aware) ----

    pub fn centerline_at(&self, seg_id: u32, d: f32) -> ([f32; 2], [f32; 2]) {
        let Some(seg) = self.get_segment(seg_id) else {
            return ([0.0, 0.0], [1.0, 0.0]);
        };
        if seg.samples.is_empty() {
            return ([0.0, 0.0], [1.0, 0.0]);
        }
        if seg.samples.len() == 1 {
            return (seg.samples[0], seg.sample_tangents[0]);
        }
        let d = d.clamp(0.0, seg.length);
        let i = match seg
            .sample_dist
            .binary_search_by(|p| p.partial_cmp(&d).unwrap_or(std::cmp::Ordering::Equal))
        {
            Ok(idx) => idx.min(seg.samples.len() - 2),
            Err(idx) => idx.saturating_sub(1).min(seg.samples.len() - 2),
        };
        let d0 = seg.sample_dist[i];
        let d1 = seg.sample_dist[i + 1];
        let t = if (d1 - d0).abs() > 1e-6 {
            ((d - d0) / (d1 - d0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let p = [
            seg.samples[i][0] + (seg.samples[i + 1][0] - seg.samples[i][0]) * t,
            seg.samples[i][1] + (seg.samples[i + 1][1] - seg.samples[i][1]) * t,
        ];
        let tx = seg.sample_tangents[i][0]
            + (seg.sample_tangents[i + 1][0] - seg.sample_tangents[i][0]) * t;
        let ty = seg.sample_tangents[i][1]
            + (seg.sample_tangents[i + 1][1] - seg.sample_tangents[i][1]) * t;
        let tl = (tx * tx + ty * ty).sqrt();
        let tangent = if tl > 1e-6 {
            [tx / tl, ty / tl]
        } else {
            seg.sample_tangents[i]
        };
        (p, tangent)
    }

    /// Shared cross-section frame for road strips and junction returns.
    /// Keeping the miter direction/scale here guarantees their mouth vertices coincide.
    pub fn cross_section_frame(
        &self,
        seg_id: u32,
        distance: f32,
    ) -> ([f32; 2], [f32; 2], [f32; 2], f32) {
        let (center, tangent) = self.centerline_at(seg_id, distance);
        if let Some(segment) = self.get_segment(seg_id) {
            let at_a = distance <= 1e-4;
            let at_b = distance >= segment.length - 1e-4;
            if at_a || at_b {
                let node = if at_a { segment.a } else { segment.b };
                let neighbors = self.neighbors(node);
                if neighbors.len() == 2 {
                    if let Some((_, other_id)) = neighbors.iter().find(|(_, id)| *id != seg_id) {
                        if let Some(other) = self.get_segment(*other_id) {
                            let other_at_a = other.a == node;
                            let other_distance = if other_at_a { 0.0 } else { other.length };
                            let (_, other_tangent) = self.centerline_at(*other_id, other_distance);
                            let other_direction = if at_a == other_at_a { -1.0 } else { 1.0 };
                            let current_left = [-tangent[1], tangent[0]];
                            let other_left = [
                                -other_tangent[1] * other_direction,
                                other_tangent[0] * other_direction,
                            ];
                            let mx = current_left[0] + other_left[0];
                            let my = current_left[1] + other_left[1];
                            let length = (mx * mx + my * my).sqrt();
                            if length > 1e-5 {
                                let left = [mx / length, my / length];
                                let dot =
                                    (left[0] * current_left[0] + left[1] * current_left[1]).abs();
                                let scale = if dot > 0.35 {
                                    (1.0 / dot).min(MAX_CROSS_SECTION_MITER)
                                } else {
                                    1.0
                                };
                                return (center, tangent, left, scale);
                            }
                        }
                    }
                }
            }
        }
        let (_, prev_tangent) = self.centerline_at(seg_id, (distance - 0.2).max(0.0));
        let (_, next_tangent) = self.centerline_at(seg_id, distance + 0.2);
        let prev_left = [-prev_tangent[1], prev_tangent[0]];
        let next_left = [-next_tangent[1], next_tangent[0]];
        let mx = prev_left[0] + next_left[0];
        let my = prev_left[1] + next_left[1];
        let length = (mx * mx + my * my).sqrt();
        let left = if length > 1e-5 {
            [mx / length, my / length]
        } else {
            [-tangent[1], tangent[0]]
        };
        let dot = (left[0] * -tangent[1] + left[1] * tangent[0]).abs();
        // Keep every lateral surface on the same bounded frame. A larger
        // road miter than curb/sidewalk miter exposes the road edge past them.
        let scale = if dot > 0.35 {
            (1.0 / dot).min(MAX_CROSS_SECTION_MITER)
        } else {
            1.0
        };
        (center, tangent, left, scale)
    }

    fn follow_height_at_distance(
        &self,
        segment: &RoadSegment,
        distance: f32,
        terrain: &Terrain,
    ) -> f32 {
        let terrain_key = (
            self.revision,
            terrain.natural_revision,
            terrain.instance_id as usize,
            terrain.cols,
            terrain.rows,
            terrain.cell_size.to_bits(),
            terrain.origin[0].to_bits(),
            terrain.origin[1].to_bits(),
        );
        {
            let cache = self.follow_height_cache.borrow();
            if cache.terrain_key == Some(terrain_key) {
                if let Some(profile) = cache.profiles.get(&segment.id) {
                    return interpolate_follow_profile(profile, distance);
                }
            }
        }

        let profiles = self.solve_follow_profiles(terrain);
        let height = profiles.get(&segment.id).map_or_else(
            || {
                let (point, _) = self.centerline_at(segment.id, distance);
                terrain.natural_height_at(point[0], point[1])
            },
            |profile| interpolate_follow_profile(profile, distance),
        );
        let mut cache = self.follow_height_cache.borrow_mut();
        cache.terrain_key = Some(terrain_key);
        cache.profiles = profiles;
        height
    }

    pub fn height_at_distance(&self, seg_id: u32, d: f32, terrain: &Terrain) -> f32 {
        let Some(seg) = self.get_segment(seg_id) else {
            return 0.0;
        };
        let terrain_offset = self
            .get_profile(seg.profile_id)
            .map_or(0.0, |profile| profile.terrain_offset);
        match seg.elevation {
            ElevationMode::Follow => {
                self.follow_height_at_distance(seg, d.clamp(0.0, seg.length), terrain)
                    + terrain_offset
            }
            ElevationMode::Fixed { a, b } => {
                let t = if seg.length > 0.0 {
                    (d / seg.length).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                a + (b - a) * t
            }
        }
    }

    pub fn profile(&self, seg_id: u32, terrain: &Terrain, step: f32) -> Vec<(f32, f32)> {
        let Some(seg) = self.get_segment(seg_id) else {
            return Vec::new();
        };
        if step <= 0.0 || seg.length <= 0.0 {
            return vec![(0.0, self.height_at_distance(seg_id, 0.0, terrain))];
        }
        let n = ((seg.length / step).ceil() as u32).max(1);
        let mut out = Vec::with_capacity(n as usize + 1);
        for i in 0..=n {
            let d = seg.length * (i as f32) / (n as f32);
            out.push((d, self.height_at_distance(seg_id, d, terrain)));
        }
        out
    }

    pub fn lane_center_offset(&self, seg_id: u32, lane: u8) -> f32 {
        let Some(seg) = self.get_segment(seg_id) else {
            return 0.0;
        };
        let rt = self
            .get_profile(seg.profile_id)
            .expect("validated road profile");
        let total = rt.lane_count_on(0) as u16 + rt.lane_count_on(1) as u16;
        let lane = (lane as u16).min(total.saturating_sub(1)) as f32;
        let lw = rt.lane_width();
        if lane < rt.lane_count_on(0) as f32 {
            (lane + 0.5) * lw
        } else {
            -(lane - rt.lane_count_on(0) as f32 + 0.5) * lw
        }
    }

    pub fn default_lane(&self, seg_id: u32, going_a_to_b: bool) -> u8 {
        let Some(seg) = self.get_segment(seg_id) else {
            return 0;
        };
        let profile = self
            .get_profile(seg.profile_id)
            .expect("validated road profile");
        let side = RoadProfile::travel_side(going_a_to_b);
        // A lane that exists, even when asked against a one-way road.
        if profile.lane_count_on(side) > 0 {
            profile.lane_index(side, 0)
        } else {
            0
        }
    }

    pub fn lane_point_on_side(&self, seg_id: u32, side: u8, lane: u8, d: f32) -> [f32; 2] {
        let (center, tangent) = self.centerline_at(seg_id, d);
        let left = [-tangent[1], tangent[0]];
        let Some(seg) = self.get_segment(seg_id) else {
            return center;
        };
        let profile = self
            .get_profile(seg.profile_id)
            .expect("validated road profile");
        let lane = lane.min(profile.lane_count_on(side).saturating_sub(1)) as f32;
        let offset = (lane + 0.5) * profile.lane_width() * if side == 0 { 1.0 } else { -1.0 };
        [center[0] + left[0] * offset, center[1] + left[1] * offset]
    }

    pub fn lane_point(&self, seg_id: u32, lane: u8, d: f32) -> [f32; 2] {
        let Some(seg) = self.get_segment(seg_id) else {
            return [0.0, 0.0];
        };
        let profile = self
            .get_profile(seg.profile_id)
            .expect("validated road profile");
        let left_count = profile.lane_count_on(0);
        if lane < left_count {
            self.lane_point_on_side(seg_id, 0, lane, d)
        } else {
            self.lane_point_on_side(seg_id, 1, lane.saturating_sub(left_count), d)
        }
    }

    pub fn sidewalk_point(&self, seg_id: u32, side: u8, d: f32) -> [f32; 2] {
        let Some(seg) = self.get_segment(seg_id) else {
            return [0.0, 0.0];
        };
        let rt = self
            .get_profile(seg.profile_id)
            .expect("validated road profile");
        let (center, tangent) = self.centerline_at(seg_id, d);
        let left = [-tangent[1], tangent[0]];
        let side = side.min(1);
        let carriageway_edge = if side == 0 {
            rt.carriageway_width_on(0)
        } else {
            -rt.carriageway_width_on(1)
        };
        let shoulder = rt.shoulder_width_on(side);
        let sidewalk = rt.sidewalk_width_on(side);
        let off = if side == 0 {
            carriageway_edge + shoulder + sidewalk * 0.5
        } else {
            carriageway_edge - shoulder - sidewalk * 0.5
        };
        [center[0] + left[0] * off, center[1] + left[1] * off]
    }

    pub fn sidewalk_side_for_direction(&self, going_a_to_b: bool) -> u8 {
        RoadProfile::travel_side(going_a_to_b)
    }

    /// Prefer the US right-hand-traffic sidewalk for the travel direction,
    /// but use the opposite side when the preferred sidewalk is absent.
    /// If neither side has a sidewalk, retain the directional side as a
    /// fallback so existing route sampling remains defined.
    pub fn sidewalk_side_for_segment(&self, seg_id: u32, going_a_to_b: bool) -> u8 {
        let Some(seg) = self.get_segment(seg_id) else {
            return self.sidewalk_side_for_direction(going_a_to_b);
        };
        let Some(profile) = self.get_profile(seg.profile_id) else {
            return self.sidewalk_side_for_direction(going_a_to_b);
        };
        let preferred = self.sidewalk_side_for_direction(going_a_to_b);
        if profile.sidewalk_width_on(preferred) > 0.01 {
            return preferred;
        }
        let other = 1 - preferred;
        if profile.sidewalk_width_on(other) > 0.01 {
            return other;
        }
        preferred
    }

    pub fn distance_along(&self, seg_id: u32, pos: [f32; 2]) -> f32 {
        let Some(seg) = self.get_segment(seg_id) else {
            return 0.0;
        };
        closest_point_on_polyline(&seg.samples, &seg.sample_dist, pos)
            .map(|(distance, _, _)| distance.clamp(0.0, seg.length))
            .unwrap_or(0.0)
    }

    pub fn nearest_lane(&self, seg_id: u32, pos: [f32; 2], _going_a_to_b: bool) -> u8 {
        let Some(seg) = self.get_segment(seg_id) else {
            return 0;
        };
        let profile = self
            .get_profile(seg.profile_id)
            .expect("validated road profile");
        let lane_width = profile.lane_width().max(0.001);
        let d = self.distance_along(seg_id, pos);
        let (center, tangent) = self.centerline_at(seg_id, d);
        let left = [-tangent[1], tangent[0]];
        let lateral = (pos[0] - center[0]) * left[0] + (pos[1] - center[1]) * left[1];
        if lateral >= 0.0 {
            let count = profile.lane_count_on(0);
            if count == 0 {
                return 0;
            }
            (lateral / lane_width)
                .floor()
                .clamp(0.0, (count - 1) as f32) as u8
        } else {
            let count = profile.lane_count_on(1);
            if count == 0 {
                return 0;
            }
            profile.lane_count_on(0)
                + ((-lateral / lane_width)
                    .floor()
                    .clamp(0.0, (count - 1) as f32) as u8)
        }
    }

    /// Return each attached road's tangent pointing outward from this endpoint.
    pub fn road_tangents_at_node(&self, node_id: u32) -> Vec<[f32; 2]> {
        self.neighbors(node_id)
            .into_iter()
            .filter_map(|(_, segment_id)| {
                let segment = self.get_segment(segment_id)?;
                let at_a = segment.a == node_id;
                let distance = if at_a { 0.0 } else { segment.length };
                let (_, tangent) = self.centerline_at(segment_id, distance);
                let direction = if at_a {
                    [-tangent[0], -tangent[1]]
                } else {
                    tangent
                };
                let length = (direction[0] * direction[0] + direction[1] * direction[1]).sqrt();
                (length.is_finite() && length > 1e-6)
                    .then_some([direction[0] / length, direction[1] / length])
            })
            .collect()
    }

    pub fn quadratic_control_aligned_to_node_tangents(
        &self,
        start_node: u32,
        end_node: u32,
        cursor: [f32; 2],
    ) -> Option<[f32; 2]> {
        let start = self.get_node(start_node)?.pos;
        let end = self.get_node(end_node)?.pos;
        let chord = [end[0] - start[0], end[1] - start[1]];
        let chord_length = (chord[0] * chord[0] + chord[1] * chord[1]).sqrt();
        if chord_length <= 1e-6 || !chord_length.is_finite() {
            return None;
        }
        let along_chord = [chord[0] / chord_length, chord[1] / chord_length];
        let closest_tangent = |node_id: u32| {
            let mut best = None;
            let mut best_dot = f32::NEG_INFINITY;
            for tangent in self.road_tangents_at_node(node_id) {
                for candidate in [tangent, [-tangent[0], -tangent[1]]] {
                    let dot = candidate[0] * along_chord[0] + candidate[1] * along_chord[1];
                    if dot > best_dot {
                        best_dot = dot;
                        best = Some(candidate);
                    }
                }
            }
            best
        };
        let start_tangent = closest_tangent(start_node);
        let end_tangent = closest_tangent(end_node);
        if let (Some(a), Some(b)) = (start_tangent, end_tangent) {
            let denominator = a[0] * b[1] - a[1] * b[0];
            if denominator.abs() > 1e-4 {
                let start_distance = (chord[0] * b[1] - chord[1] * b[0]) / denominator;
                let end_distance = (a[0] * chord[1] - a[1] * chord[0]) / denominator;
                let max_distance = chord_length * 4.0;
                if start_distance > 0.0
                    && end_distance > 0.0
                    && start_distance <= max_distance
                    && end_distance <= max_distance
                {
                    return Some([
                        start[0] + a[0] * start_distance,
                        start[1] + a[1] * start_distance,
                    ]);
                }
            }
        }
        if let Some(tangent) = start_tangent {
            let distance = ((cursor[0] - start[0]).powi(2) + (cursor[1] - start[1]).powi(2)).sqrt();
            return Some([
                start[0] + tangent[0] * distance,
                start[1] + tangent[1] * distance,
            ]);
        }
        if let Some(tangent) = end_tangent {
            let distance = ((cursor[0] - end[0]).powi(2) + (cursor[1] - end[1]).powi(2)).sqrt();
            return Some([
                end[0] - tangent[0] * distance,
                end[1] - tangent[1] * distance,
            ]);
        }
        None
    }
}

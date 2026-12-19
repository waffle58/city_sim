use serde::{Deserialize, Serialize};
use crate::terrain::Terrain;

// ---------- Road type ----------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoadType {
    pub name: String,
    pub width: f32,
    pub lanes: u8,
    pub speed: f32,
    pub texture: String,
    pub sidewalk_width: f32,
}

impl RoadType {
    pub fn street() -> Self {
        RoadType {
            name: "street".into(),
            width: 6.0,
            lanes: 2,
            speed: 8.0,
            texture: String::new(),
            sidewalk_width: 1.5,
        }
    }
}

// ---------- Nodes, curves, elevation ----------

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct RoadNode {
    pub id: u32,
    pub pos: [f32; 2],
}

/// How a curve's centerline is shaped between its endpoint nodes.
/// `CubicBezier` uses two world-position control points; endpoints come
/// from the nodes. More variants (Arc, Clothoid, Polyline) can be added
/// later without touching any callers.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum CurveType {
    CubicBezier { ctrl_a: [f32; 2], ctrl_b: [f32; 2] },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum ElevationMode {
    Follow,
    Fixed { a: f32, b: f32 },
}

// ---------- Segment ----------

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoadSegment {
    pub id: u32,
    pub a: u32,
    pub b: u32,
    pub road_type: u16,
    pub elevation: ElevationMode,
    pub curve: Option<CurveType>,
    /// Total centerline length (arc length for curves).
    pub length: f32,
    /// Baked centerline samples. First = node a's pos, last = node b's pos.
    #[serde(skip)]
    pub samples: Vec<[f32; 2]>,
    /// Cumulative distance from a for each sample; `sample_dist.last() == length`.
    #[serde(skip)]
    pub sample_dist: Vec<f32>,
    /// Unit tangent at each sample, in the direction of travel a→b.
    #[serde(skip)]
    pub sample_tangents: Vec<[f32; 2]>,
}

// ---------- Graph ----------

#[derive(Clone, Debug)]
pub struct TerrainRequest {
    pub segment_id: u32,
    pub cells: Vec<(u32, u32, u16)>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Roads {
    pub types: Vec<RoadType>,
    pub nodes: Vec<RoadNode>,
    pub segments: Vec<RoadSegment>,
    #[serde(skip)]
    pub revision: u32,
    #[serde(skip)]
    adjacency: Vec<Vec<u32>>,
}

impl Default for Roads {
    fn default() -> Self {
        Roads {
            types: vec![RoadType::street()],
            nodes: Vec::new(),
            segments: Vec::new(),
            revision: 0,
            adjacency: Vec::new(),
        }
    }
}

// ---------- Bake helpers ----------

fn bezier(p0: [f32; 2], p1: [f32; 2], p2: [f32; 2], p3: [f32; 2], t: f32) -> [f32; 2] {
    let mt = 1.0 - t;
    let a = mt * mt * mt;
    let b = 3.0 * mt * mt * t;
    let c = 3.0 * mt * t * t;
    let d = t * t * t;
    [
        a * p0[0] + b * p1[0] + c * p2[0] + d * p3[0],
        a * p0[1] + b * p1[1] + c * p2[1] + d * p3[1],
    ]
}

fn compute_tangents(samples: &[[f32; 2]]) -> Vec<[f32; 2]> {
    let n = samples.len();
    let mut tangents = Vec::with_capacity(n);
    for i in 0..n {
        let (dx, dy) = if n < 2 {
            (1.0, 0.0)
        } else if i == 0 {
            (samples[1][0] - samples[0][0], samples[1][1] - samples[0][1])
        } else if i == n - 1 {
            (samples[n - 1][0] - samples[n - 2][0], samples[n - 1][1] - samples[n - 2][1])
        } else {
            (samples[i + 1][0] - samples[i - 1][0], samples[i + 1][1] - samples[i - 1][1])
        };
        let len = (dx * dx + dy * dy).sqrt();
        tangents.push(if len > 1e-6 { [dx / len, dy / len] } else { [1.0, 0.0] });
    }
    tangents
}

fn bake_segment(
    pa: [f32; 2],
    pb: [f32; 2],
    curve: &Option<CurveType>,
) -> (Vec<[f32; 2]>, Vec<f32>, Vec<[f32; 2]>, f32) {
    let samples: Vec<[f32; 2]> = match curve {
        None => vec![pa, pb],
        Some(CurveType::CubicBezier { ctrl_a, ctrl_b }) => {
            // Rough length via 32 samples.
            let rough_n = 32;
            let mut rough_len = 0.0;
            let mut prev = pa;
            for i in 1..=rough_n {
                let t = i as f32 / rough_n as f32;
                let p = bezier(pa, *ctrl_a, *ctrl_b, pb, t);
                let dx = p[0] - prev[0];
                let dy = p[1] - prev[1];
                rough_len += (dx * dx + dy * dy).sqrt();
                prev = p;
            }
            let n = ((rough_len / 2.0).ceil() as i32).max(16).min(128) as usize;
            let mut out = Vec::with_capacity(n + 1);
            for i in 0..=n {
                let t = i as f32 / n as f32;
                out.push(bezier(pa, *ctrl_a, *ctrl_b, pb, t));
            }
            out
        }
    };

    let n = samples.len();
    let mut sample_dist = Vec::with_capacity(n);
    sample_dist.push(0.0);
    for i in 1..n {
        let dx = samples[i][0] - samples[i - 1][0];
        let dy = samples[i][1] - samples[i - 1][1];
        sample_dist.push(sample_dist[i - 1] + (dx * dx + dy * dy).sqrt());
    }
    let length = *sample_dist.last().unwrap_or(&0.0);
    let sample_tangents = compute_tangents(&samples);
    (samples, sample_dist, sample_tangents, length)
}

// ---------- Roads impl ----------

impl Roads {
    pub fn add_type(&mut self, rt: RoadType) -> u16 {
        let id = self.types.len() as u16;
        self.types.push(rt);
        self.revision += 1;
        id
    }

    pub fn add_node(&mut self, pos: [f32; 2]) -> u32 {
        let id = self.nodes.len() as u32;
        self.nodes.push(RoadNode { id, pos });
        self.adjacency.push(Vec::new());
        self.revision += 1;
        id
    }

    pub fn add_segment(&mut self, a: u32, b: u32, road_type: u16) -> Result<u32, String> {
        self.add_full(a, b, road_type, ElevationMode::Follow, None)
    }

    pub fn add_curved_segment(
        &mut self,
        a: u32, b: u32, road_type: u16,
        ctrl_a: [f32; 2], ctrl_b: [f32; 2],
    ) -> Result<u32, String> {
        self.add_full(
            a, b, road_type, ElevationMode::Follow,
            Some(CurveType::CubicBezier { ctrl_a, ctrl_b }),
        )
    }

    pub fn add_segment_with_elevation(
        &mut self, a: u32, b: u32, road_type: u16, elevation: ElevationMode,
    ) -> Result<u32, String> {
        self.add_full(a, b, road_type, elevation, None)
    }

    pub fn add_curved_segment_with_elevation(
        &mut self,
        a: u32, b: u32, road_type: u16,
        ctrl_a: [f32; 2], ctrl_b: [f32; 2],
        elevation: ElevationMode,
    ) -> Result<u32, String> {
        self.add_full(
            a, b, road_type, elevation,
            Some(CurveType::CubicBezier { ctrl_a, ctrl_b }),
        )
    }

    fn add_full(
        &mut self,
        a: u32, b: u32, road_type: u16,
        elevation: ElevationMode, curve: Option<CurveType>,
    ) -> Result<u32, String> {
        if a == b { return Err("segment endpoints must differ".into()); }
        if a as usize >= self.nodes.len() || b as usize >= self.nodes.len() {
            return Err(format!("unknown node in segment {}-{}", a, b));
        }
        if road_type as usize >= self.types.len() {
            return Err(format!("unknown road type {}", road_type));
        }
        if self.segment_between(a, b).is_some() {
            return Err(format!("segment {}-{} already exists", a, b));
        }
        let pa = self.nodes[a as usize].pos;
        let pb = self.nodes[b as usize].pos;
        let (samples, sample_dist, sample_tangents, length) = bake_segment(pa, pb, &curve);

        let id = self.segments.len() as u32;
        self.segments.push(RoadSegment {
            id, a, b, road_type, elevation, curve, length,
            samples, sample_dist, sample_tangents,
        });
        self.adjacency[a as usize].push(id);
        self.adjacency[b as usize].push(id);
        self.revision += 1;
        Ok(id)
    }

    pub fn segment_between(&self, a: u32, b: u32) -> Option<u32> {
        self.adjacency.get(a as usize)?.iter().copied().find(|&s| {
            let seg = &self.segments[s as usize];
            (seg.a == a && seg.b == b) || (seg.a == b && seg.b == a)
        })
    }

    pub fn neighbors(&self, node: u32) -> Vec<(u32, u32)> {
        let Some(list) = self.adjacency.get(node as usize) else {
            return Vec::new();
        };
        list.iter().map(|&s| {
            let seg = &self.segments[s as usize];
            let other = if seg.a == node { seg.b } else { seg.a };
            (other, s)
        }).collect()
    }

    /// Call after loading a save.
    pub fn rebuild_adjacency(&mut self) {
        self.adjacency = vec![Vec::new(); self.nodes.len()];
        for seg in &self.segments {
            if (seg.a as usize) < self.adjacency.len() {
                self.adjacency[seg.a as usize].push(seg.id);
            }
            if (seg.b as usize) < self.adjacency.len() {
                self.adjacency[seg.b as usize].push(seg.id);
            }
        }
        self.rebake_all();
    }

    /// Recompute baked samples/tangents from node positions + control points.
    /// Needed after load (samples aren't serialized) and after any future
    /// node-move edit.
    pub fn rebake_all(&mut self) {
        for i in 0..self.segments.len() {
            let pa = self.nodes[self.segments[i].a as usize].pos;
            let pb = self.nodes[self.segments[i].b as usize].pos;
            let curve = self.segments[i].curve.clone();
            let (samples, sample_dist, sample_tangents, length) = bake_segment(pa, pb, &curve);
            self.segments[i].samples = samples;
            self.segments[i].sample_dist = sample_dist;
            self.segments[i].sample_tangents = sample_tangents;
            self.segments[i].length = length;
        }
    }

    // ---------- Centerline lookup ----------

    /// Centerline point and unit tangent at distance `d` from endpoint a.
    /// Works for straight and curved segments identically (binary search
    /// on `sample_dist`, linear interpolation between adjacent samples).
    pub fn centerline_at(&self, seg_id: u32, d: f32) -> ([f32; 2], [f32; 2]) {
        let seg = &self.segments[seg_id as usize];
        if seg.samples.is_empty() {
            return ([0.0, 0.0], [1.0, 0.0]);
        }
        if seg.samples.len() == 1 {
            return (seg.samples[0], seg.sample_tangents[0]);
        }
        let d = d.clamp(0.0, seg.length);
        let i = match seg.sample_dist.binary_search_by(|p| {
            p.partial_cmp(&d).unwrap_or(std::cmp::Ordering::Equal)
        }) {
            Ok(idx) => idx.min(seg.samples.len() - 2),
            Err(idx) => idx.saturating_sub(1).min(seg.samples.len() - 2),
        };
        let d0 = seg.sample_dist[i];
        let d1 = seg.sample_dist[i + 1];
        let t = if (d1 - d0).abs() > 1e-6 { ((d - d0) / (d1 - d0)).clamp(0.0, 1.0) } else { 0.0 };
        let p = [
            seg.samples[i][0] + (seg.samples[i + 1][0] - seg.samples[i][0]) * t,
            seg.samples[i][1] + (seg.samples[i + 1][1] - seg.samples[i][1]) * t,
        ];
        let tx = seg.sample_tangents[i][0]
            + (seg.sample_tangents[i + 1][0] - seg.sample_tangents[i][0]) * t;
        let ty = seg.sample_tangents[i][1]
            + (seg.sample_tangents[i + 1][1] - seg.sample_tangents[i][1]) * t;
        let tl = (tx * tx + ty * ty).sqrt();
        let tangent = if tl > 1e-6 { [tx / tl, ty / tl] } else { seg.sample_tangents[i] };
        (p, tangent)
    }

    // ---------- Heights ----------

    pub fn height_at_distance(&self, seg_id: u32, d: f32, terrain: &Terrain) -> f32 {
        let Some(seg) = self.segments.get(seg_id as usize) else { return 0.0; };
        let t = if seg.length > 0.0 { (d / seg.length).clamp(0.0, 1.0) } else { 0.0 };
        match seg.elevation {
            ElevationMode::Follow => {
                let pa = self.nodes[seg.a as usize].pos;
                let pb = self.nodes[seg.b as usize].pos;
                let ha = terrain.height_at(pa[0], pa[1]);
                let hb = terrain.height_at(pb[0], pb[1]);
                ha + (hb - ha) * t
            }
            ElevationMode::Fixed { a, b } => a + (b - a) * t,
        }
    }

    pub fn profile(&self, seg_id: u32, terrain: &Terrain, step: f32) -> Vec<(f32, f32)> {
        let Some(seg) = self.segments.get(seg_id as usize) else { return Vec::new(); };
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

    // ---------- Lane geometry (works for straight and curved) ----------

    /// Signed distance of lane `lane`'s center from the centerline, in sim
    /// units. Positive = left of direction a→b. Lane 0 is rightmost when
    /// travelling a→b (right-hand traffic); lane (lanes-1) rightmost when
    /// travelling b→a.
    pub fn lane_center_offset(&self, seg_id: u32, lane: u8) -> f32 {
        let seg = &self.segments[seg_id as usize];
        let rt = &self.types[seg.road_type as usize];
        let n = rt.lanes.max(1);
        let lw = rt.width / n as f32;
        let half = rt.width * 0.5;
        let lane = lane.min(n - 1) as f32;
        -half + (lane + 0.5) * lw
    }

    pub fn default_lane(&self, seg_id: u32, going_a_to_b: bool) -> u8 {
        let seg = &self.segments[seg_id as usize];
        let n = self.types[seg.road_type as usize].lanes.max(1);
        if going_a_to_b { 0 } else { n - 1 }
    }

    /// Sim-plane (x, y) position of lane `lane` at distance `d` from a.
    /// For a straight segment this reduces to the old linear math; for a
    /// curve it uses the centerline tangent at `d`.
    pub fn lane_point(&self, seg_id: u32, lane: u8, d: f32) -> [f32; 2] {
        let (center, tangent) = self.centerline_at(seg_id, d);
        let left = [-tangent[1], tangent[0]];
        let off = self.lane_center_offset(seg_id, lane);
        [center[0] + left[0] * off, center[1] + left[1] * off]
    }

    /// Distance along the centerline of the closest point to `pos`.
    /// Clamped to [0, length]. Generalizes the straight-line projection.
    pub fn distance_along(&self, seg_id: u32, pos: [f32; 2]) -> f32 {
        let seg = &self.segments[seg_id as usize];
        if seg.samples.len() < 2 { return 0.0; }
        let mut best_d = 0.0;
        let mut best_sq = f32::MAX;
        for i in 0..seg.samples.len() - 1 {
            let p0 = seg.samples[i];
            let p1 = seg.samples[i + 1];
            let dx = p1[0] - p0[0];
            let dy = p1[1] - p0[1];
            let len_sq = dx * dx + dy * dy;
            if len_sq < 1e-9 { continue; }
            let t = (((pos[0] - p0[0]) * dx + (pos[1] - p0[1]) * dy) / len_sq).clamp(0.0, 1.0);
            let proj_x = p0[0] + t * dx;
            let proj_y = p0[1] + t * dy;
            let sq = (pos[0] - proj_x).powi(2) + (pos[1] - proj_y).powi(2);
            if sq < best_sq {
                best_sq = sq;
                best_d = seg.sample_dist[i] + t * (seg.sample_dist[i + 1] - seg.sample_dist[i]);
            }
        }
        best_d.clamp(0.0, seg.length)
    }

    pub fn nearest_lane(&self, seg_id: u32, pos: [f32; 2], _going_a_to_b: bool) -> u8 {
        let seg = &self.segments[seg_id as usize];
        let rt = &self.types[seg.road_type as usize];
        let n = rt.lanes.max(1);
        let lw = rt.width / n as f32;
        let d = self.distance_along(seg_id, pos);
        let (center, tangent) = self.centerline_at(seg_id, d);
        let left = [-tangent[1], tangent[0]];
        let perp = (pos[0] - center[0]) * left[0] + (pos[1] - center[1]) * left[1];
        let from_right = perp + rt.width * 0.5;
        ((from_right / lw).floor() as i32).clamp(0, n as i32 - 1) as u8
    }

    pub fn terrain_requests(&self, _terrain: &Terrain) -> Vec<TerrainRequest> {
        Vec::new()
    }
}

// ---------- tests ----------

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Terrain;

    #[test]
    fn straight_basics() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([30.0, 40.0]);
        let s = r.add_segment(a, b, 0).unwrap();
        assert!((r.segments[s as usize].length - 50.0).abs() < 1e-3);
        assert_eq!(r.neighbors(a), vec![(b, s)]);
        assert_eq!(r.neighbors(b), vec![(a, s)]);
    }

    #[test]
    fn bad_segments_rejected() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([10.0, 0.0]);
        assert!(r.add_segment(a, a, 0).is_err());
        assert!(r.add_segment(a, 99, 0).is_err());
        assert!(r.add_segment(a, b, 7).is_err());
        assert!(r.add_segment(a, b, 0).is_ok());
        assert!(r.add_segment(b, a, 0).is_err());
    }

    #[test]
    fn curved_segment_bakes_and_differs_from_straight() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([40.0, 0.0]);
        let straight = r.add_segment(a, b, 0).unwrap();
        let straight_len = r.segments[straight as usize].length;

        let mut r2 = Roads::default();
        let a2 = r2.add_node([0.0, 0.0]);
        let b2 = r2.add_node([40.0, 0.0]);
        let curved = r2.add_curved_segment(a2, b2, 0, [0.0, 20.0], [40.0, 20.0]).unwrap();
        let curved_len = r2.segments[curved as usize].length;

        assert!(curved_len > straight_len, "curved length {} should exceed straight {}", curved_len, straight_len);
        // Midpoint should be near y=15 (Bezier midpoint of control points) — not on the x-axis.
        let (mid, _) = r2.centerline_at(curved, curved_len * 0.5);
        assert!((mid[0] - 20.0).abs() < 2.0);
        assert!(mid[1] > 5.0, "mid should be off the straight line, got y={}", mid[1]);
    }

    #[test]
    fn centerline_at_interpolates_endpoints() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([40.0, 0.0]);
        let c = r.add_curved_segment(a, b, 0, [0.0, 20.0], [40.0, 20.0]).unwrap();
        let len = r.segments[c as usize].length;
        let (p0, _) = r.centerline_at(c, 0.0);
        let (p1, _) = r.centerline_at(c, len);
        assert!((p0[0]).abs() < 1e-3 && (p0[1]).abs() < 1e-3);
        assert!((p1[0] - 40.0).abs() < 1e-3 && (p1[1]).abs() < 1e-3);
    }

    #[test]
    fn lane_offsets_are_symmetric_straight() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([10.0, 0.0]);
        let s = r.add_segment(a, b, 0).unwrap();
        assert!((r.lane_center_offset(s, 0) - (-1.5)).abs() < 1e-6);
        assert!((r.lane_center_offset(s, 1) - 1.5).abs() < 1e-6);
    }

    #[test]
    fn lane_point_straight_matches_old_behavior() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([10.0, 0.0]);
        let s = r.add_segment(a, b, 0).unwrap();
        let p = r.lane_point(s, 0, 5.0);
        assert!((p[0] - 5.0).abs() < 1e-6);
        assert!((p[1] + 1.5).abs() < 1e-6);
    }

    #[test]
    fn lane_point_follows_curve_offset() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([40.0, 0.0]);
        let c = r.add_curved_segment(a, b, 0, [0.0, 20.0], [40.0, 20.0]).unwrap();
        let len = r.segments[c as usize].length;
        // At midpoint the tangent is roughly +x (curve is symmetric), so lane offset is roughly +y.
        let center = r.centerline_at(c, len * 0.5).0;
        let p0 = r.lane_point(c, 0, len * 0.5);
        let p1 = r.lane_point(c, 1, len * 0.5);
        // Lane 0 and lane 1 are 3 units apart (width 6), on opposite sides.
        assert!(((p1[0] - p0[0]).powi(2) + (p1[1] - p0[1]).powi(2)).sqrt() - 3.0 < 1.0);
        // Both should be off-center from the centerline.
        let d0 = ((p0[0] - center[0]).powi(2) + (p0[1] - center[1]).powi(2)).sqrt();
        assert!((d0 - 1.5).abs() < 0.5);
    }

    #[test]
    fn default_lane_is_rightmost() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([10.0, 0.0]);
        let s = r.add_segment(a, b, 0).unwrap();
        assert_eq!(r.default_lane(s, true), 0);
        assert_eq!(r.default_lane(s, false), 1);
    }

    #[test]
    fn nearest_lane_snaps_straight() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([10.0, 0.0]);
        let s = r.add_segment(a, b, 0).unwrap();
        let p0 = r.lane_point(s, 0, 5.0);
        assert_eq!(r.nearest_lane(s, p0, true), 0);
        let p1 = r.lane_point(s, 1, 5.0);
        assert_eq!(r.nearest_lane(s, p1, false), 1);
    }

    #[test]
    fn nearest_lane_snaps_curved() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([40.0, 0.0]);
        let c = r.add_curved_segment(a, b, 0, [0.0, 20.0], [40.0, 20.0]).unwrap();
        let len = r.segments[c as usize].length;
        let p0 = r.lane_point(c, 0, len * 0.5);
        assert_eq!(r.nearest_lane(c, p0, true), 0);
        let p1 = r.lane_point(c, 1, len * 0.5);
        assert_eq!(r.nearest_lane(c, p1, false), 1);
    }

    #[test]
    fn distance_along_projects_and_clamps() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([10.0, 0.0]);
        let s = r.add_segment(a, b, 0).unwrap();
        assert!((r.distance_along(s, [3.0, 0.0]) - 3.0).abs() < 1e-6);
        assert!((r.distance_along(s, [3.0, 2.0]) - 3.0).abs() < 1e-6);
        assert!((r.distance_along(s, [-5.0, 0.0]) - 0.0).abs() < 1e-6);
        assert!((r.distance_along(s, [20.0, 0.0]) - 10.0).abs() < 1e-6);
    }

    #[test]
    fn height_at_distance_works_on_curves() {
        let mut t = Terrain::flat(4, 4, 1.0, 0);
        t.set_raw(0, 0, 0);
        t.set_raw(4, 0, 100);  // rise to the east
        let mut r = Roads::default();
        let a = r.add_node([-2.0, 0.0]);
        let b = r.add_node([2.0, 0.0]);
        let c = r.add_curved_segment(a, b, 0, [-2.0, 1.0], [2.0, 1.0]).unwrap();
        let len = r.segments[c as usize].length;
        let h0 = r.height_at_distance(c, 0.0, &t);
        let h1 = r.height_at_distance(c, len, &t);
        // Follow mode: linear interpolation between endpoint heights.
        let hm = r.height_at_distance(c, len * 0.5, &t);
        assert!(((h0 + h1) * 0.5 - hm).abs() < 0.01);
    }

    #[test]
    fn rebake_restores_samples_after_clearing() {
        let mut r = Roads::default();
        let a = r.add_node([0.0, 0.0]);
        let b = r.add_node([40.0, 0.0]);
        let c = r.add_curved_segment(a, b, 0, [0.0, 20.0], [40.0, 20.0]).unwrap();
        let original_len = r.segments[c as usize].length;
        let original_mid = r.centerline_at(c, original_len * 0.5).0;
        // Simulate load: clear derived data.
        for seg in &mut r.segments {
            seg.samples.clear();
            seg.sample_dist.clear();
            seg.sample_tangents.clear();
            seg.length = 0.0;
        }
        r.rebake_all();
        assert!((r.segments[c as usize].length - original_len).abs() < 1e-3);
        let mid = r.centerline_at(c, original_len * 0.5).0;
        assert!((mid[0] - original_mid[0]).abs() < 1e-3);
        assert!((mid[1] - original_mid[1]).abs() < 1e-3);
    }
}
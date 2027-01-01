use crate::terrain::Terrain;
use serde::{Deserialize, Serialize};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

mod dead_end;
mod earthworks;
mod grading;
pub use dead_end::DeadEnd;
pub use earthworks::RoadGrader;
#[cfg(test)]
use grading::FOLLOW_ROAD_MAX_GRADE;

const MAX_CROSS_SECTION_MITER: f32 = 1.08;

const ROAD_SPATIAL_CELL_SIZE: f32 = 32.0;
// Straight roads are stored as two endpoints. Add intermediate index samples so
// long segments remain discoverable away from their endpoints.
const ROAD_SEGMENT_INDEX_SPACING: f32 = 8.0;
const ROAD_SEGMENT_INDEX_PADDING: f32 = ROAD_SEGMENT_INDEX_SPACING * 0.5 + 0.1;

#[derive(Clone, Debug, Default)]
struct SpatialBuckets {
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

fn stale_spatial_revision() -> Cell<u32> {
    Cell::new(u32::MAX)
}

const TRAVEL_SIDE_A_TO_B: u8 = 0;
const TRAVEL_SIDE_B_TO_A: u8 = 1;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoadDirection {
    #[default]
    TwoWay,
    OneWayAToB,
    OneWayBToA,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
/// Road dimensions use metres; speed_limit uses metres per second.
pub struct RoadProfile {
    #[serde(default)]
    pub id: u32,
    pub name: String,
    #[serde(default = "default_profile_category")]
    pub category: String,
    pub width: f32,
    /// Legacy total lane count. New profiles use per-direction counts below.
    pub lanes: u8,
    /// Lanes on the left/right of a driver heading from A to B. Traffic keeps
    /// right, so the right lanes lead to B and the left lanes lead to A.
    #[serde(default)]
    pub left_lanes: Option<u8>,
    #[serde(default)]
    pub right_lanes: Option<u8>,
    #[serde(default)]
    pub direction: RoadDirection,
    #[serde(alias = "speed", default = "default_speed_limit")]
    pub speed_limit: f32,
    #[serde(alias = "texture", default = "default_surface")]
    pub surface: String,
    /// Legacy symmetric sidewalk width, used when side-specific values are absent.
    pub sidewalk_width: f32,
    #[serde(default)]
    pub shoulder_width: f32,
    /// Optional per-side overrides allow asymmetric cross-sections without breaking older saves.
    #[serde(default)]
    pub left_sidewalk_width: Option<f32>,
    #[serde(default)]
    pub right_sidewalk_width: Option<f32>,
    #[serde(default)]
    pub left_shoulder_width: Option<f32>,
    #[serde(default)]
    pub right_shoulder_width: Option<f32>,
    /// Reserved cross-section budget for a future median.
    #[serde(default)]
    pub median_width: f32,
    #[serde(default = "default_terrain_blend_width")]
    pub terrain_blend_width: f32,
    #[serde(default)]
    pub terrain_offset: f32,
    #[serde(default = "default_center_marking_style")]
    pub center_marking_style: String,
    #[serde(default = "default_center_marking_color")]
    pub center_marking_color: String,
    #[serde(default = "default_lane_marking_style")]
    pub lane_marking_style: String,
    #[serde(default = "default_lane_marking_color")]
    pub lane_marking_color: String,
    #[serde(default = "default_edge_marking_color")]
    pub edge_marking_color: String,
    #[serde(default = "default_curb_height")]
    pub curb_height: f32,
    #[serde(default = "default_curb_width")]
    pub curb_width: f32,
}

/// Signed lateral boundaries for one side of a road, measured from the baked
/// centerline along the normal (-z, x) of the A-to-B tangent. In the world (+x
/// east, +z south) that normal points to the right: side 0, positive, is the
/// profile's right and carries A-to-B traffic; side 1, negative, is its left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoadSideCrossSection {
    pub side: u8,
    pub sign: f32,
    pub carriageway_edge: f32,
    pub shoulder_inner: f32,
    pub shoulder_outer: f32,
    pub curb_inner: f32,
    pub curb_outer: f32,
    pub sidewalk_inner: f32,
    pub sidewalk_outer: f32,
}

fn default_profile_category() -> String {
    "Small".into()
}
fn default_speed_limit() -> f32 {
    8.0
}
fn default_surface() -> String {
    "asphalt".into()
}
fn default_terrain_blend_width() -> f32 {
    1.5
}
fn default_center_marking_style() -> String {
    "dashed".into()
}
fn default_center_marking_color() -> String {
    "yellow".into()
}
fn default_lane_marking_style() -> String {
    "dashed".into()
}
fn default_lane_marking_color() -> String {
    "white".into()
}
fn default_edge_marking_color() -> String {
    "white".into()
}
fn default_curb_height() -> f32 {
    0.15
}
fn default_curb_width() -> f32 {
    0.15
}

impl RoadProfile {
    pub fn validate(&self) -> Result<(), String> {
        if self.name.trim().is_empty() {
            return Err("road profile name cannot be empty".into());
        }
        if self.category.trim().is_empty() {
            return Err("road profile category cannot be empty".into());
        }
        if !self.width.is_finite() || self.width <= 0.0 {
            return Err(
                "road profile total cross-section width must be finite and positive".into(),
            );
        }
        let total_lanes = self.lane_count_on(0) as u16 + self.lane_count_on(1) as u16;
        if total_lanes == 0 || total_lanes > 32 {
            return Err("road profile must have between 1 and 32 total lanes".into());
        }
        if self.direction == RoadDirection::OneWayAToB
            && (self.lane_count_on(0) == 0 || self.lane_count_on(1) != 0)
        {
            return Err("A-to-B one-way profiles require lanes only on the right side".into());
        }
        if self.direction == RoadDirection::OneWayBToA
            && (self.lane_count_on(1) == 0 || self.lane_count_on(0) != 0)
        {
            return Err("B-to-A one-way profiles require lanes only on the left side".into());
        }
        if !self.speed_limit.is_finite() || self.speed_limit < 0.0 {
            return Err("road profile speed limit must be finite and non-negative".into());
        }
        for (name, value) in [
            ("sidewalk", self.sidewalk_width),
            ("shoulder", self.shoulder_width),
            (
                "left sidewalk",
                self.left_sidewalk_width.unwrap_or(self.sidewalk_width),
            ),
            (
                "right sidewalk",
                self.right_sidewalk_width.unwrap_or(self.sidewalk_width),
            ),
            (
                "left shoulder",
                self.left_shoulder_width.unwrap_or(self.shoulder_width),
            ),
            (
                "right shoulder",
                self.right_shoulder_width.unwrap_or(self.shoulder_width),
            ),
            ("median", self.median_width),
            ("terrain blend", self.terrain_blend_width),
            ("curb height", self.curb_height),
            ("curb width", self.curb_width),
        ] {
            if !value.is_finite() || value < 0.0 {
                return Err(format!(
                    "road profile {} width must be finite and non-negative",
                    name
                ));
            }
        }
        if !self.terrain_offset.is_finite() {
            return Err("road profile terrain offset must be finite".into());
        }
        if self.surface.trim().is_empty() {
            return Err("road profile surface cannot be empty".into());
        }
        for (name, style) in [
            ("center", &self.center_marking_style),
            ("lane", &self.lane_marking_style),
        ] {
            if !["none", "dashed", "solid", "double"].contains(&style.as_str()) {
                return Err(format!(
                    "{} marking style must be none, dashed, solid, or double",
                    name
                ));
            }
        }
        for (name, color) in [
            ("center", &self.center_marking_color),
            ("lane", &self.lane_marking_color),
            ("edge", &self.edge_marking_color),
        ] {
            if !["white", "yellow"].contains(&color.as_str()) {
                return Err(format!("{} marking color must be white or yellow", name));
            }
        }
        let lane_width = self.lane_width();
        if !self.carriageway_width().is_finite()
            || self.carriageway_width() <= 0.0
            || lane_width < MIN_LANE_WIDTH
        {
            return Err(format!(
                "road profile leaves {:.2} m per lane; minimum lane width is {:.2} m",
                lane_width, MIN_LANE_WIDTH
            ));
        }
        Ok(())
    }

    /// Return the configured lane count on a physical side. Missing values are
    /// interpreted from the legacy total lane count and direction.
    pub fn lane_count_on(&self, side: u8) -> u8 {
        let explicit = if side == 0 {
            self.right_lanes
        } else {
            self.left_lanes
        };
        explicit.unwrap_or_else(|| match self.direction {
            RoadDirection::TwoWay => {
                if side == 0 {
                    self.lanes - self.lanes / 2
                } else {
                    self.lanes / 2
                }
            }
            RoadDirection::OneWayAToB => {
                if side == TRAVEL_SIDE_A_TO_B {
                    self.lanes
                } else {
                    0
                }
            }
            RoadDirection::OneWayBToA => {
                if side == TRAVEL_SIDE_B_TO_A {
                    self.lanes
                } else {
                    0
                }
            }
        })
    }

    pub fn effective_direction(&self) -> RoadDirection {
        if self.direction != RoadDirection::TwoWay {
            return self.direction;
        }
        match (self.lane_count_on(0), self.lane_count_on(1)) {
            (0, back) if back > 0 => RoadDirection::OneWayBToA,
            (ahead, 0) if ahead > 0 => RoadDirection::OneWayAToB,
            _ => RoadDirection::TwoWay,
        }
    }

    /// Side whose lanes drive in this direction, under right-hand traffic.
    pub fn travel_side(a_to_b: bool) -> u8 {
        if a_to_b {
            TRAVEL_SIDE_A_TO_B
        } else {
            TRAVEL_SIDE_B_TO_A
        }
    }

    /// Index across the whole road (side 0 first) of a lane counted from the
    /// centerline on one side.
    pub fn lane_index(&self, side: u8, lane: u8) -> u8 {
        if side == 0 {
            lane
        } else {
            self.lane_count_on(0) + lane
        }
    }

    pub fn carriageway_width_on(&self, side: u8) -> f32 {
        self.lane_width() * self.lane_count_on(side) as f32
    }

    pub fn sidewalk_width_on(&self, side: u8) -> f32 {
        if side == 0 {
            self.right_sidewalk_width.unwrap_or(self.sidewalk_width)
        } else {
            self.left_sidewalk_width.unwrap_or(self.sidewalk_width)
        }
    }

    pub fn shoulder_width_on(&self, side: u8) -> f32 {
        if side == 0 {
            self.right_shoulder_width.unwrap_or(self.shoulder_width)
        } else {
            self.left_shoulder_width.unwrap_or(self.shoulder_width)
        }
    }

    /// Return one ordered side of the full road cross-section.
    pub fn cross_section_on(&self, side: u8) -> RoadSideCrossSection {
        let side = side.min(1);
        let sign = if side == 0 { 1.0 } else { -1.0 };
        let carriageway_edge = if side == 0 {
            self.carriageway_width_on(0)
        } else {
            -self.carriageway_width_on(1)
        };
        let shoulder_inner = carriageway_edge;
        let shoulder_outer = shoulder_inner + sign * self.shoulder_width_on(side);
        let curb_inner = shoulder_outer;
        let curb_outer = curb_inner + sign * self.curb_width.min(self.sidewalk_width_on(side));
        RoadSideCrossSection {
            side,
            sign,
            carriageway_edge,
            shoulder_inner,
            shoulder_outer,
            curb_inner,
            curb_outer,
            sidewalk_inner: curb_outer,
            sidewalk_outer: shoulder_outer + sign * self.sidewalk_width_on(side),
        }
    }

    /// Width reserved for vehicle lanes after sidewalks, shoulders, and median.
    pub fn carriageway_width(&self) -> f32 {
        self.width
            - self.sidewalk_width_on(0)
            - self.sidewalk_width_on(1)
            - self.shoulder_width_on(0)
            - self.shoulder_width_on(1)
            - self.median_width
    }

    pub fn lane_width(&self) -> f32 {
        let total = (self.lane_count_on(0) as u16 + self.lane_count_on(1) as u16).max(1);
        self.carriageway_width() / total as f32
    }

    /// Steepest rise over run allowed for a road built at fixed heights; faster
    /// roads must be gentler.
    pub fn max_grade(&self) -> f32 {
        if self.speed_limit >= 20.0 {
            0.08
        } else if self.speed_limit >= 15.0 {
            0.10
        } else {
            0.15
        }
    }

    pub fn default_profiles() -> Vec<Self> {
        vec![
            Self {
                id: 0,
                name: "Local Street".into(),
                category: "Small".into(),
                width: 9.5,
                lanes: 2,
                left_lanes: None,
                right_lanes: None,
                direction: RoadDirection::TwoWay,
                speed_limit: 8.0,
                surface: "asphalt".into(),
                sidewalk_width: 1.5,
                shoulder_width: 0.25,
                left_sidewalk_width: None,
                right_sidewalk_width: None,
                left_shoulder_width: None,
                right_shoulder_width: None,
                median_width: 0.0,
                terrain_blend_width: 1.5,
                terrain_offset: 0.0,
                center_marking_style: "dashed".into(),
                center_marking_color: "yellow".into(),
                lane_marking_style: "dashed".into(),
                lane_marking_color: "white".into(),
                edge_marking_color: "white".into(),
                curb_height: 0.15,
                curb_width: 0.15,
            },
            Self {
                id: 1,
                name: "Avenue".into(),
                category: "Medium".into(),
                width: 17.0,
                lanes: 4,
                left_lanes: None,
                right_lanes: None,
                direction: RoadDirection::TwoWay,
                speed_limit: 13.9,
                surface: "asphalt".into(),
                sidewalk_width: 2.0,
                shoulder_width: 0.5,
                left_sidewalk_width: None,
                right_sidewalk_width: None,
                left_shoulder_width: None,
                right_shoulder_width: None,
                median_width: 0.0,
                terrain_blend_width: 1.5,
                terrain_offset: 0.0,
                center_marking_style: "dashed".into(),
                center_marking_color: "yellow".into(),
                lane_marking_style: "dashed".into(),
                lane_marking_color: "white".into(),
                edge_marking_color: "white".into(),
                curb_height: 0.15,
                curb_width: 0.15,
            },
            Self {
                id: 2,
                name: "Boulevard".into(),
                category: "Large".into(),
                width: 25.0,
                lanes: 6,
                left_lanes: None,
                right_lanes: None,
                direction: RoadDirection::TwoWay,
                speed_limit: 16.7,
                surface: "asphalt".into(),
                sidewalk_width: 2.5,
                shoulder_width: 1.0,
                left_sidewalk_width: None,
                right_sidewalk_width: None,
                left_shoulder_width: None,
                right_shoulder_width: None,
                median_width: 0.0,
                terrain_blend_width: 1.5,
                terrain_offset: 0.0,
                center_marking_style: "double".into(),
                center_marking_color: "yellow".into(),
                lane_marking_style: "dashed".into(),
                lane_marking_color: "white".into(),
                edge_marking_color: "white".into(),
                curb_height: 0.15,
                curb_width: 0.15,
            },
            Self {
                id: 3,
                name: "Highway".into(),
                category: "Highway".into(),
                width: 16.0,
                lanes: 4,
                left_lanes: None,
                right_lanes: None,
                direction: RoadDirection::TwoWay,
                speed_limit: 27.8,
                surface: "asphalt".into(),
                sidewalk_width: 0.0,
                shoulder_width: 1.0,
                left_sidewalk_width: None,
                right_sidewalk_width: None,
                left_shoulder_width: None,
                right_shoulder_width: None,
                median_width: 0.0,
                terrain_blend_width: 0.0,
                terrain_offset: 0.0,
                center_marking_style: "double".into(),
                center_marking_color: "yellow".into(),
                lane_marking_style: "dashed".into(),
                lane_marking_color: "white".into(),
                edge_marking_color: "white".into(),
                curb_height: 0.15,
                curb_width: 0.15,
            },
        ]
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
/// Horizontal world position in metres; the bridge maps it 1:1 to Godot's x/z plane.
pub struct RoadNode {
    pub id: u32,
    pub pos: [f32; 2],
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum CurveType {
    CubicBezier { ctrl_a: [f32; 2], ctrl_b: [f32; 2] },
    QuadraticBezier { ctrl: [f32; 2] },
    CircularArc { sweep_angle: f32 },
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum ElevationMode {
    Follow,
    Fixed { a: f32, b: f32 },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RoadSegment {
    pub id: u32,
    pub a: u32,
    pub b: u32,
    #[serde(alias = "road_type")]
    pub profile_id: u32,
    pub elevation: ElevationMode,
    pub curve: Option<CurveType>,
    /// Baked centerline length in world metres.
    pub length: f32,
    #[serde(skip)]
    pub samples: Arc<Vec<[f32; 2]>>,
    #[serde(skip)]
    pub sample_dist: Arc<Vec<f32>>,
    #[serde(skip)]
    pub sample_tangents: Arc<Vec<[f32; 2]>>,
}

/// One triangle of an at-grade junction surface. Surface identity is data-driven
/// so junction topology is not coupled to the renderer's current material list.
#[derive(Clone, Debug, PartialEq)]
pub struct JunctionTriangle {
    pub positions: [[f32; 3]; 3],
    pub surface: String,
}

#[derive(Clone, Debug)]
struct FollowHeightProfile {
    step: f32,
    heights: Vec<f32>,
}

#[derive(Debug, Default)]
struct FollowHeightCache {
    terrain_key: Option<(u32, u32, usize, u32, u32, u32, u32, u32)>,
    profiles: HashMap<u32, FollowHeightProfile>,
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

/// Remembers a manual split so a cancelled road placement can restore it exactly.
#[derive(Clone, Debug)]
struct SplitRecord {
    node: u32,
    seg: u32,
    new_seg: u32,
    curve: Option<CurveType>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Roads {
    #[serde(alias = "types", default = "RoadProfile::default_profiles")]
    pub profiles: Vec<RoadProfile>,
    #[serde(default)]
    pub next_profile_id: u32,
    pub nodes: Vec<RoadNode>,
    pub segments: Vec<RoadSegment>,
    pub next_node_id: u32,
    pub next_segment_id: u32,
    /// The map's highways became roads of this graph, so the map must not
    /// draw them again. False in older saves.
    #[serde(default)]
    pub map_highways: bool,
    /// Levelled starting ground as x, z and radius, for the camera and for
    /// clearing its trees.
    #[serde(default)]
    pub start_area: Option<[f32; 3]>,
    #[serde(skip)]
    pub revision: u32,
    /// Changes only when rendered road geometry or its profile changes.
    /// Isolated node placement updates `revision` but not this counter.
    #[serde(skip)]
    pub geometry_revision: u32,
    #[serde(skip)]
    adjacency: Vec<Vec<u32>>,
    #[serde(skip)]
    node_map: HashMap<u32, usize>,
    #[serde(skip)]
    seg_map: HashMap<u32, usize>,
    #[serde(skip)]
    node_buckets: RefCell<Arc<SpatialBuckets>>,
    #[serde(skip)]
    segment_buckets: RefCell<Arc<SpatialBuckets>>,
    #[serde(skip, default = "stale_spatial_revision")]
    node_buckets_revision: Cell<u32>,
    #[serde(skip, default = "stale_spatial_revision")]
    segment_buckets_revision: Cell<u32>,
    #[serde(skip, default)]
    follow_height_cache: RefCell<FollowHeightCache>,
    #[serde(skip)]
    split_records: Vec<SplitRecord>,
}

impl Roads {
    fn clone_impl(&self) -> Self {
        Self {
            profiles: self.profiles.clone(),
            next_profile_id: self.next_profile_id,
            nodes: self.nodes.clone(),
            segments: self.segments.clone(),
            next_node_id: self.next_node_id,
            next_segment_id: self.next_segment_id,
            map_highways: self.map_highways,
            start_area: self.start_area,
            revision: self.revision,
            geometry_revision: self.geometry_revision,
            adjacency: self.adjacency.clone(),
            node_map: self.node_map.clone(),
            seg_map: self.seg_map.clone(),
            node_buckets: RefCell::new(Arc::clone(&*self.node_buckets.borrow())),
            segment_buckets: RefCell::new(Arc::clone(&*self.segment_buckets.borrow())),
            node_buckets_revision: Cell::new(self.node_buckets_revision.get()),
            segment_buckets_revision: Cell::new(self.segment_buckets_revision.get()),
            follow_height_cache: RefCell::new(FollowHeightCache::default()),
            split_records: self.split_records.clone(),
        }
    }
}

impl Clone for Roads {
    fn clone(&self) -> Self {
        self.clone_impl()
    }
}

impl Default for Roads {
    fn default() -> Self {
        Roads {
            profiles: RoadProfile::default_profiles(),
            next_profile_id: 4,
            nodes: Vec::new(),
            segments: Vec::new(),
            next_node_id: 0,
            next_segment_id: 0,
            map_highways: false,
            start_area: None,
            revision: 0,
            geometry_revision: 0,
            adjacency: Vec::new(),
            node_map: HashMap::new(),
            seg_map: HashMap::new(),
            node_buckets: RefCell::new(Arc::new(SpatialBuckets::default())),
            segment_buckets: RefCell::new(Arc::new(SpatialBuckets::default())),
            node_buckets_revision: stale_spatial_revision(),
            segment_buckets_revision: stale_spatial_revision(),
            follow_height_cache: RefCell::new(FollowHeightCache::default()),
            split_records: Vec::new(),
        }
    }
}

pub const MIN_LANE_WIDTH: f32 = 2.5;

const CURVE_ROUGH_SAMPLES: usize = 32;
const CURVE_SAMPLE_SPACING: f32 = 0.25;
const CURVE_MIN_SAMPLES: usize = 16;
const CURVE_MAX_SAMPLES: usize = 512;

fn lerp2(a: [f32; 2], b: [f32; 2], t: f32) -> [f32; 2] {
    [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
}

fn circular_arc_parameters(pa: [f32; 2], pb: [f32; 2], sweep: f32) -> Option<([f32; 2], f32, f32)> {
    let chord = [pb[0] - pa[0], pb[1] - pa[1]];
    let chord_length = (chord[0] * chord[0] + chord[1] * chord[1]).sqrt();
    let half_sweep = sweep * 0.5;
    let sin_half = half_sweep.sin();
    let tan_half = half_sweep.tan();
    if chord_length <= 1e-6 || sin_half.abs() <= 1e-6 || tan_half.abs() <= 1e-6 {
        return None;
    }
    let center_offset = chord_length / (2.0 * tan_half);
    let center = [
        (pa[0] + pb[0]) * 0.5 - chord[1] / chord_length * center_offset,
        (pa[1] + pb[1]) * 0.5 + chord[0] / chord_length * center_offset,
    ];
    let radius = chord_length / (2.0 * sin_half.abs());
    let start_angle = (pa[1] - center[1]).atan2(pa[0] - center[0]);
    if center.iter().all(|value| value.is_finite()) && radius.is_finite() && start_angle.is_finite()
    {
        Some((center, radius, start_angle))
    } else {
        None
    }
}

fn arc_sweep_through(pa: [f32; 2], pb: [f32; 2], through: [f32; 2]) -> Option<f32> {
    let determinant = 2.0
        * (pa[0] * (pb[1] - through[1])
            + pb[0] * (through[1] - pa[1])
            + through[0] * (pa[1] - pb[1]));
    if !determinant.is_finite() || determinant.abs() <= 1e-5 {
        return None;
    }
    let a_sq = pa[0] * pa[0] + pa[1] * pa[1];
    let b_sq = pb[0] * pb[0] + pb[1] * pb[1];
    let c_sq = through[0] * through[0] + through[1] * through[1];
    let center = [
        (a_sq * (pb[1] - through[1]) + b_sq * (through[1] - pa[1]) + c_sq * (pa[1] - pb[1]))
            / determinant,
        (a_sq * (through[0] - pb[0]) + b_sq * (pa[0] - through[0]) + c_sq * (pb[0] - pa[0]))
            / determinant,
    ];
    let angle = |point: [f32; 2]| (point[1] - center[1]).atan2(point[0] - center[0]);
    let start_angle = angle(pa);
    let end_angle = angle(pb);
    let through_angle = angle(through);
    let end_ccw = (end_angle - start_angle).rem_euclid(std::f32::consts::TAU);
    let through_ccw = (through_angle - start_angle).rem_euclid(std::f32::consts::TAU);
    let sweep = if through_ccw <= end_ccw {
        end_ccw
    } else {
        end_ccw - std::f32::consts::TAU
    };
    (sweep.is_finite() && sweep.abs() > 1e-4).then_some(sweep)
}

/// Evaluate every currently supported road geometry using one parameterization.
/// A missing curve is the straight-line special case.
fn curve_position(pa: [f32; 2], pb: [f32; 2], curve: &Option<CurveType>, t: f32) -> [f32; 2] {
    let t = t.clamp(0.0, 1.0);
    let mt = 1.0 - t;
    match curve {
        None => lerp2(pa, pb, t),
        Some(CurveType::QuadraticBezier { ctrl }) => [
            mt * mt * pa[0] + 2.0 * mt * t * ctrl[0] + t * t * pb[0],
            mt * mt * pa[1] + 2.0 * mt * t * ctrl[1] + t * t * pb[1],
        ],
        Some(CurveType::CubicBezier { ctrl_a, ctrl_b }) => {
            let a = mt * mt * mt;
            let b = 3.0 * mt * mt * t;
            let c = 3.0 * mt * t * t;
            let d = t * t * t;
            [
                a * pa[0] + b * ctrl_a[0] + c * ctrl_b[0] + d * pb[0],
                a * pa[1] + b * ctrl_a[1] + c * ctrl_b[1] + d * pb[1],
            ]
        }
        Some(CurveType::CircularArc { sweep_angle }) => {
            if t <= 0.0 {
                return pa;
            }
            if t >= 1.0 {
                return pb;
            }
            if let Some((center, radius, start_angle)) =
                circular_arc_parameters(pa, pb, *sweep_angle)
            {
                let angle = start_angle + sweep_angle * t;
                [
                    center[0] + radius * angle.cos(),
                    center[1] + radius * angle.sin(),
                ]
            } else {
                lerp2(pa, pb, t)
            }
        }
    }
}

/// Analytic derivative with respect to the normalized curve parameter.
/// Points along the centreline a road between two points would take.
fn path_points(
    from: [f32; 2],
    to: [f32; 2],
    curve: Option<&CurveType>,
    steps: usize,
) -> Vec<[f32; 2]> {
    let curve = curve.cloned();
    (0..=steps)
        .map(|i| curve_position(from, to, &curve, i as f32 / steps as f32))
        .collect()
}

pub(crate) fn path_length(from: [f32; 2], to: [f32; 2], curve: Option<&CurveType>) -> f32 {
    path_points(from, to, curve, 64)
        .windows(2)
        .map(|p| (p[1][0] - p[0][0]).hypot(p[1][1] - p[0][1]))
        .sum()
}

fn curve_derivative(pa: [f32; 2], pb: [f32; 2], curve: &Option<CurveType>, t: f32) -> [f32; 2] {
    let t = t.clamp(0.0, 1.0);
    let mt = 1.0 - t;
    match curve {
        None => [pb[0] - pa[0], pb[1] - pa[1]],
        Some(CurveType::QuadraticBezier { ctrl }) => [
            2.0 * (mt * (ctrl[0] - pa[0]) + t * (pb[0] - ctrl[0])),
            2.0 * (mt * (ctrl[1] - pa[1]) + t * (pb[1] - ctrl[1])),
        ],
        Some(CurveType::CubicBezier { ctrl_a, ctrl_b }) => [
            3.0 * (mt * mt * (ctrl_a[0] - pa[0])
                + 2.0 * mt * t * (ctrl_b[0] - ctrl_a[0])
                + t * t * (pb[0] - ctrl_b[0])),
            3.0 * (mt * mt * (ctrl_a[1] - pa[1])
                + 2.0 * mt * t * (ctrl_b[1] - ctrl_a[1])
                + t * t * (pb[1] - ctrl_b[1])),
        ],
        Some(CurveType::CircularArc { sweep_angle }) => {
            if let Some((_center, radius, start_angle)) =
                circular_arc_parameters(pa, pb, *sweep_angle)
            {
                let angle = start_angle + sweep_angle * t;
                let scale = radius * sweep_angle;
                [-angle.sin() * scale, angle.cos() * scale]
            } else {
                [pb[0] - pa[0], pb[1] - pa[1]]
            }
        }
    }
}

/// Split a curve at normalized parameter t using de Casteljau subdivision.
/// The two returned curves reproduce the original geometry on [0,t] and [t,1].
/// Rise between two roads at which they cross without joining.
pub const GRADE_SEPARATION_M: f32 = 4.5;
/// Height difference that still makes a smooth junction of two fixed roads.
const JOIN_STEP_M: f32 = 0.3;

/// (second half, first half) of a segment cut at fraction `t`.
fn split_heights(elevation: ElevationMode, t: f32) -> (ElevationMode, ElevationMode) {
    match elevation {
        ElevationMode::Follow => (elevation, elevation),
        ElevationMode::Fixed { a, b } => {
            let mid = a + (b - a) * t;
            (
                ElevationMode::Fixed { a: mid, b },
                ElevationMode::Fixed { a, b: mid },
            )
        }
    }
}

fn split_curve(
    pa: [f32; 2],
    pb: [f32; 2],
    curve: &Option<CurveType>,
    t: f32,
) -> (Option<CurveType>, Option<CurveType>) {
    let t = t.clamp(0.0, 1.0);
    match curve {
        None => (None, None),
        Some(CurveType::QuadraticBezier { ctrl }) => {
            let q0 = lerp2(pa, *ctrl, t);
            let q1 = lerp2(*ctrl, pb, t);
            (
                Some(CurveType::QuadraticBezier { ctrl: q0 }),
                Some(CurveType::QuadraticBezier { ctrl: q1 }),
            )
        }
        Some(CurveType::CubicBezier { ctrl_a, ctrl_b }) => {
            let q0 = lerp2(pa, *ctrl_a, t);
            let q1 = lerp2(*ctrl_a, *ctrl_b, t);
            let q2 = lerp2(*ctrl_b, pb, t);
            let r0 = lerp2(q0, q1, t);
            let r1 = lerp2(q1, q2, t);
            (
                Some(CurveType::CubicBezier {
                    ctrl_a: q0,
                    ctrl_b: r0,
                }),
                Some(CurveType::CubicBezier {
                    ctrl_a: r1,
                    ctrl_b: q2,
                }),
            )
        }
        Some(CurveType::CircularArc { sweep_angle }) => (
            Some(CurveType::CircularArc {
                sweep_angle: sweep_angle * t,
            }),
            Some(CurveType::CircularArc {
                sweep_angle: sweep_angle * (1.0 - t),
            }),
        ),
    }
}

fn compute_curve_tangents(
    pa: [f32; 2],
    pb: [f32; 2],
    curve: &Option<CurveType>,
    sample_count: usize,
    samples: &[[f32; 2]],
) -> Vec<[f32; 2]> {
    samples
        .iter()
        .enumerate()
        .map(|(i, _)| {
            let t = if sample_count > 0 {
                i as f32 / sample_count as f32
            } else {
                0.0
            };
            let derivative = curve_derivative(pa, pb, curve, t);
            let len = (derivative[0] * derivative[0] + derivative[1] * derivative[1]).sqrt();
            if len > 1e-6 {
                [derivative[0] / len, derivative[1] / len]
            } else if samples.len() > 1 {
                let (before, after) = if i == 0 {
                    (samples[0], samples[1])
                } else if i + 1 == samples.len() {
                    (samples[i - 1], samples[i])
                } else {
                    (samples[i - 1], samples[i + 1])
                };
                let dx = after[0] - before[0];
                let dy = after[1] - before[1];
                let fallback_len = (dx * dx + dy * dy).sqrt();
                if fallback_len > 1e-6 {
                    [dx / fallback_len, dy / fallback_len]
                } else {
                    [1.0, 0.0]
                }
            } else {
                [1.0, 0.0]
            }
        })
        .collect()
}

/// Bake all supported curve types through the shared evaluator. The rough pass
/// chooses a bounded sample count; distances and tangents are derived from the
/// exact same ordered sample set.
fn bake_segment(
    pa: [f32; 2],
    pb: [f32; 2],
    curve: &Option<CurveType>,
) -> (Vec<[f32; 2]>, Vec<f32>, Vec<[f32; 2]>, f32) {
    let mut rough_len = 0.0;
    let mut previous = pa;
    for i in 1..=CURVE_ROUGH_SAMPLES {
        let t = i as f32 / CURVE_ROUGH_SAMPLES as f32;
        let point = curve_position(pa, pb, curve, t);
        let dx = point[0] - previous[0];
        let dy = point[1] - previous[1];
        rough_len += (dx * dx + dy * dy).sqrt();
        previous = point;
    }

    let samples: Vec<[f32; 2]> = if curve.is_none() {
        // Preserve the existing two-point representation for straight roads.
        vec![pa, pb]
    } else {
        let sample_count = ((rough_len / CURVE_SAMPLE_SPACING).ceil() as usize)
            .clamp(CURVE_MIN_SAMPLES, CURVE_MAX_SAMPLES);
        (0..=sample_count)
            .map(|i| curve_position(pa, pb, curve, i as f32 / sample_count as f32))
            .collect()
    };
    let sample_count = samples.len().saturating_sub(1);

    let mut sample_dist = Vec::with_capacity(samples.len());
    sample_dist.push(0.0);
    for pair in samples.windows(2) {
        let dx = pair[1][0] - pair[0][0];
        let dy = pair[1][1] - pair[0][1];
        let next = sample_dist.last().copied().unwrap_or(0.0) + (dx * dx + dy * dy).sqrt();
        sample_dist.push(next);
    }
    let length = sample_dist.last().copied().unwrap_or(0.0);
    let sample_tangents = compute_curve_tangents(pa, pb, curve, sample_count, &samples);
    (samples, sample_dist, sample_tangents, length)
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
fn closest_point_on_polyline(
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

pub fn arclength_to_param(sample_dist: &[f32], d: f32) -> f32 {
    if sample_dist.len() < 2 {
        return 0.0;
    }
    let total = *sample_dist.last().unwrap_or(&0.0);
    if total <= 0.0 {
        return 0.0;
    }
    let d = d.clamp(0.0, total);
    let i = sample_dist.partition_point(|&sd| sd <= d);
    if i == 0 {
        return 0.0;
    }
    if i >= sample_dist.len() {
        return 1.0;
    }
    let d0 = sample_dist[i - 1];
    let d1 = sample_dist[i];
    let frac = if (d1 - d0).abs() > 1e-6 {
        (d - d0) / (d1 - d0)
    } else {
        0.0
    };
    let n = (sample_dist.len() - 1) as f32;
    ((i - 1) as f32 + frac) / n
}

impl Roads {
    pub fn get_profile(&self, id: u32) -> Option<&RoadProfile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }

    pub fn normalize_profiles(&mut self) {
        if self.profiles.is_empty() {
            self.profiles = RoadProfile::default_profiles();
        }
        let mut seen = std::collections::HashSet::new();
        let duplicate_ids = self.profiles.iter().any(|profile| !seen.insert(profile.id));
        if duplicate_ids {
            // Legacy saves stored segment profile references as vector indices.
            for (index, profile) in self.profiles.iter_mut().enumerate() {
                profile.id = index as u32;
            }
        }
        if let Some(max_id) = self.profiles.iter().map(|profile| profile.id).max() {
            self.next_profile_id = self.next_profile_id.max(max_id.saturating_add(1));
        }
        for profile in &mut self.profiles {
            if profile.category.trim().is_empty() {
                profile.category = default_profile_category();
            }
            if profile.surface.trim().is_empty() {
                profile.surface = default_surface();
            }

            // Older road-type records stored width as carriageway-only width.
            // When the allocated sidewalks/shoulders would make such a profile
            // invalid under the total-width model, migrate that legacy value.
            // Valid current-format profiles remain unchanged.
            let allocated = profile.sidewalk_width_on(0)
                + profile.sidewalk_width_on(1)
                + profile.shoulder_width_on(0)
                + profile.shoulder_width_on(1)
                + profile.median_width;
            let legacy_lane_width = profile.width / profile.lanes.max(1) as f32;
            let current_lane_width = (profile.width - allocated) / profile.lanes.max(1) as f32;
            if legacy_lane_width >= MIN_LANE_WIDTH
                && current_lane_width < MIN_LANE_WIDTH
                && allocated.is_finite()
                && allocated > 0.0
            {
                profile.width += allocated;
            }
        }
    }

    pub fn add_profile(&mut self, mut profile: RoadProfile) -> Result<u32, String> {
        profile.validate()?;
        let id = self.next_profile_id;
        self.next_profile_id = id
            .checked_add(1)
            .ok_or_else(|| "road profile ID space exhausted".to_string())?;
        profile.id = id;
        self.profiles.push(profile);
        self.revision += 1;
        Ok(id)
    }

    pub fn update_profile(&mut self, id: u32, mut profile: RoadProfile) -> Result<(), String> {
        profile.validate()?;
        let Some(index) = self.profiles.iter().position(|existing| existing.id == id) else {
            return Err(format!("unknown road profile {}", id));
        };
        profile.id = id;
        self.profiles[index] = profile;
        self.revision += 1;
        self.geometry_revision += 1;
        Ok(())
    }

    pub fn delete_profile(&mut self, id: u32) -> Result<(), String> {
        if self.profiles.len() <= 1 {
            return Err("at least one road profile must remain".into());
        }
        if self.segments.iter().any(|segment| segment.profile_id == id) {
            return Err(format!(
                "road profile {} is still assigned to a segment",
                id
            ));
        }
        let Some(index) = self.profiles.iter().position(|profile| profile.id == id) else {
            return Err(format!("unknown road profile {}", id));
        };
        self.profiles.remove(index);
        self.revision += 1;
        Ok(())
    }

    /// Take back the nodes and segments of `old`. Road types stay as they are
    /// now, plus any deleted one that a restored segment still needs.
    pub(crate) fn restore(&mut self, old: &Roads) {
        let mut next = old.clone();
        let mut profiles = self.profiles.clone();
        for profile in &old.profiles {
            let used = old.segments.iter().any(|s| s.profile_id == profile.id);
            if used && !profiles.iter().any(|p| p.id == profile.id) {
                profiles.push(profile.clone());
            }
        }
        next.profiles = profiles;
        next.next_profile_id = self.next_profile_id.max(old.next_profile_id);
        next.next_node_id = self.next_node_id.max(old.next_node_id);
        next.next_segment_id = self.next_segment_id.max(old.next_segment_id);
        next.revision = self.revision + 1;
        next.geometry_revision = self.geometry_revision + 1;
        *self = next;
    }

    pub fn set_segment_profile(&mut self, segment_id: u32, profile_id: u32) -> bool {
        if self.get_profile(profile_id).is_none() {
            return false;
        }
        let Some(seg) = self.get_segment_mut(segment_id) else {
            return false;
        };
        seg.profile_id = profile_id;
        self.revision += 1;
        self.geometry_revision += 1;
        true
    }

    pub fn can_traverse(&self, segment_id: u32, from: u32, to: u32) -> bool {
        let Some(segment) = self.get_segment(segment_id) else {
            return false;
        };
        let Some(profile) = self.get_profile(segment.profile_id) else {
            return false;
        };
        match profile.effective_direction() {
            RoadDirection::TwoWay => true,
            RoadDirection::OneWayAToB => from == segment.a && to == segment.b,
            RoadDirection::OneWayBToA => from == segment.b && to == segment.a,
        }
    }

    pub fn add_node(&mut self, pos: [f32; 2]) -> u32 {
        let id = self.next_node_id;
        self.next_node_id = id.checked_add(1).expect("road node ID space exhausted");
        let idx = self.nodes.len();
        self.nodes.push(RoadNode { id, pos });
        self.adjacency.push(Vec::new());
        self.node_map.insert(id, idx);
        self.revision += 1;
        id
    }

    // ---- Lookups ----

    pub fn get_node(&self, id: u32) -> Option<&RoadNode> {
        self.node_map.get(&id).map(|&i| &self.nodes[i])
    }

    pub(crate) fn node_index(&self, id: u32) -> Option<usize> {
        self.node_map.get(&id).copied()
    }

    pub fn get_segment(&self, id: u32) -> Option<&RoadSegment> {
        self.seg_map.get(&id).map(|&i| &self.segments[i])
    }

    /// Reject malformed persisted graphs before rebuilding their lookup maps.
    pub fn validate_ids(&self) -> Result<(), String> {
        let mut profile_ids = std::collections::HashSet::with_capacity(self.profiles.len());
        for profile in &self.profiles {
            profile.validate()?;
            if !profile_ids.insert(profile.id) {
                return Err(format!("duplicate road profile ID {}", profile.id));
            }
        }
        let mut node_ids = std::collections::HashSet::with_capacity(self.nodes.len());
        for node in &self.nodes {
            if !node_ids.insert(node.id) {
                return Err(format!("duplicate road node ID {}", node.id));
            }
        }

        let mut segment_ids = std::collections::HashSet::with_capacity(self.segments.len());
        for seg in &self.segments {
            if !segment_ids.insert(seg.id) {
                return Err(format!("duplicate road segment ID {}", seg.id));
            }
            if !profile_ids.contains(&seg.profile_id) {
                return Err(format!(
                    "road segment {} references missing profile {}",
                    seg.id, seg.profile_id
                ));
            }
            if !node_ids.contains(&seg.a) || !node_ids.contains(&seg.b) {
                return Err(format!(
                    "road segment {} references missing endpoint(s) {}-{}",
                    seg.id, seg.a, seg.b
                ));
            }
        }
        Ok(())
    }

    fn get_segment_mut(&mut self, id: u32) -> Option<&mut RoadSegment> {
        let idx = *self.seg_map.get(&id)?;
        self.segments.get_mut(idx)
    }

    fn node_pos(&self, id: u32) -> [f32; 2] {
        self.get_node(id).map(|n| n.pos).unwrap_or([0.0, 0.0])
    }

    // ---- Maps / adjacency ----

    fn rebuild_maps(&mut self) {
        // Persistent IDs are independent of vector positions. Repair stale
        // allocation counters when rebuilding derived state after a load.
        if let Some(max_id) = self.nodes.iter().map(|n| n.id).max() {
            self.next_node_id = self.next_node_id.max(max_id.saturating_add(1));
        }
        if let Some(max_id) = self.segments.iter().map(|s| s.id).max() {
            self.next_segment_id = self.next_segment_id.max(max_id.saturating_add(1));
        }
        if let Some(max_id) = self.profiles.iter().map(|profile| profile.id).max() {
            self.next_profile_id = self.next_profile_id.max(max_id.saturating_add(1));
        }

        self.node_map.clear();
        self.node_map.reserve(self.nodes.len());
        for (idx, node) in self.nodes.iter().enumerate() {
            self.node_map.insert(node.id, idx);
        }
        self.seg_map.clear();
        self.seg_map.reserve(self.segments.len());
        for (idx, seg) in self.segments.iter().enumerate() {
            self.seg_map.insert(seg.id, idx);
        }
    }

    fn rebuild_seg_map(&mut self) {
        self.seg_map.clear();
        for (idx, seg) in self.segments.iter().enumerate() {
            self.seg_map.insert(seg.id, idx);
        }
    }

    fn rebuild_node_map(&mut self) {
        self.node_map.clear();
        for (idx, node) in self.nodes.iter().enumerate() {
            self.node_map.insert(node.id, idx);
        }
    }

    pub fn rebuild_adjacency(&mut self) {
        self.rebuild_maps();
        self.adjacency = vec![Vec::new(); self.nodes.len()];
        for seg in &self.segments {
            if let Some(&aidx) = self.node_map.get(&seg.a) {
                self.adjacency[aidx].push(seg.id);
            }
            if let Some(&bidx) = self.node_map.get(&seg.b) {
                self.adjacency[bidx].push(seg.id);
            }
        }
        self.rebake_all();
    }

    pub fn rebake_all(&mut self) {
        for i in 0..self.segments.len() {
            let (a_id, b_id) = (self.segments[i].a, self.segments[i].b);
            let pa = self.node_pos(a_id);
            let pb = self.node_pos(b_id);
            let curve = self.segments[i].curve.clone();
            let (samples, sample_dist, sample_tangents, length) = bake_segment(pa, pb, &curve);
            self.segments[i].samples = Arc::new(samples);
            self.segments[i].sample_dist = Arc::new(sample_dist);
            self.segments[i].sample_tangents = Arc::new(sample_tangents);
            self.segments[i].length = length;
        }
    }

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

    fn add_full(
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
        for seg in &mut self.segments {
            let da = deltas.get(&seg.a).copied();
            let db = deltas.get(&seg.b).copied();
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
        self.rebake_all();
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
    fn segment_candidates(&self, pos: [f32; 2], radius: f32) -> Vec<u32> {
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
    fn split_segment_at_node(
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

    fn line_segment_intersection(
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

    pub fn remove_trailing_orphan_nodes(&mut self) -> u32 {
        let mut removed = 0;
        while !self.nodes.is_empty() {
            let last = self.nodes.len() - 1;
            if !self.adjacency[last].is_empty() {
                break;
            }
            let node_id = self.nodes[last].id;
            self.nodes.pop();
            self.adjacency.pop();
            self.node_map.remove(&node_id);
            removed += 1;
            self.revision += 1;
        }
        removed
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

// ---- Tests unchanged in spirit — updated to use get_segment/get_node where needed ----
#[cfg(test)]
mod tests;

#[cfg(test)]
mod grading_tests;

#[cfg(test)]
mod spatial_pick_tests;

#[cfg(test)]
mod terrain_follow_tests {
    use super::*;

    #[test]
    fn orphan_cleanup_only_removes_nodes_created_by_the_cancelled_action() {
        let mut roads = Roads::default();
        let unrelated_orphan = roads.add_node([0.0, 0.0]);
        let pending_orphan = roads.add_node([10.0, 0.0]);
        let connected_a = roads.add_node([20.0, 0.0]);
        let connected_b = roads.add_node([30.0, 0.0]);
        roads.add_segment(connected_a, connected_b, 0).unwrap();

        assert_eq!(roads.remove_orphan_nodes(&[pending_orphan]), 1);
        assert!(roads.get_node(unrelated_orphan).is_some());
        assert!(roads.get_node(pending_orphan).is_none());
        assert!(roads.get_node(connected_a).is_some());
        assert!(roads.get_node(connected_b).is_some());
    }

    #[test]
    fn cancelling_a_placement_rejoins_the_roads_it_split() {
        let mut roads = Roads::default();
        let a = roads.add_node([0.0, 0.0]);
        let b = roads.add_node([60.0, 0.0]);
        let segment = roads
            .add_quadratic_segment_with_elevation(a, b, 0, [30.0, 20.0], ElevationMode::Follow)
            .unwrap();
        roads.rebuild_adjacency();
        let length = roads.get_segment(segment).unwrap().length;

        let (first, _) = roads.split_segment(segment, length * 0.6).unwrap();
        let (second, _) = roads.split_segment(segment, length * 0.2).unwrap();
        let loose = roads.add_node([5.0, 40.0]);

        assert_eq!(roads.cancel_nodes(&[first, second, loose]), 3);
        assert_eq!(roads.nodes.len(), 2);
        assert_eq!(roads.segments.len(), 1);
        let restored = roads.get_segment(segment).unwrap();
        assert_eq!((restored.a, restored.b), (a, b));
        assert!((restored.length - length).abs() < 1e-3);
    }

    #[test]
    fn following_roads_track_and_smooth_terrain_between_their_nodes() {
        let mut terrain = Terrain::flat(32, 32, 1.0, 0);
        terrain.set_raw(16, 16, 100);
        let mut roads = Roads::default();
        let start = [terrain.origin[0] + 4.0, terrain.origin[1] + 16.0];
        let end = [terrain.origin[0] + 28.0, terrain.origin[1] + 16.0];
        let a = roads.add_node(start);
        let b = roads.add_node(end);
        let segment_id = roads.add_segment(a, b, 0).unwrap();
        let segment = roads.get_segment(segment_id).unwrap();

        let start_height = roads.height_at_distance(segment_id, 0.0, &terrain);
        let midpoint_height = roads.height_at_distance(segment_id, segment.length * 0.5, &terrain);
        let end_height = roads.height_at_distance(segment_id, segment.length, &terrain);

        assert_eq!(start_height, 0.0);
        assert!(midpoint_height > 0.0);
        assert!(midpoint_height < 5.0);
        assert_eq!(end_height, 0.0);
    }

    #[test]
    fn terrain_follow_profiles_apply_offsets_but_fixed_roads_remain_absolute() {
        let terrain = Terrain::flat(32, 32, 1.0, 0);
        let mut roads = Roads::default();
        let a = roads.add_node([-8.0, 0.0]);
        let b = roads.add_node([8.0, 0.0]);
        let segment_id = roads.add_segment(a, b, 0).unwrap();
        let mut profile = roads.get_profile(0).unwrap().clone();
        profile.terrain_offset = -2.5;
        roads.update_profile(0, profile).unwrap();

        assert!((roads.height_at_distance(segment_id, 8.0, &terrain) + 2.5).abs() < 1e-4);

        roads.get_segment_mut(segment_id).unwrap().elevation =
            ElevationMode::Fixed { a: 3.0, b: 3.0 };
        assert!((roads.height_at_distance(segment_id, 8.0, &terrain) - 3.0).abs() < 1e-4);
    }
}

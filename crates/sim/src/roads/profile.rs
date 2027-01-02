//! Road profiles: cross-sections, lane layout, validation and the built-in set.

use super::*;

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

pub const MIN_LANE_WIDTH: f32 = 2.5;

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
}

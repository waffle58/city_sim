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

mod crossings;
mod curve;
mod edit;
mod geometry;
mod profile;
mod spatial;
mod split;
pub use curve::*;
pub use profile::*;
use geometry::*;
use spatial::*;

const MAX_CROSS_SECTION_MITER: f32 = 1.08;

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
    /// Where the map's highways leave the city. Made from the map, never saved.
    #[serde(skip)]
    pub(crate) exits: Vec<crate::highways::exits::Exit>,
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
            exits: self.exits.clone(),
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
            exits: Vec::new(),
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

impl Roads {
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
            self.rebake(i);
        }
    }

    fn rebake(&mut self, i: usize) {
        let pa = self.node_pos(self.segments[i].a);
        let pb = self.node_pos(self.segments[i].b);
        let (samples, sample_dist, sample_tangents, length) =
            bake_segment(pa, pb, &self.segments[i].curve);
        self.segments[i].samples = Arc::new(samples);
        self.segments[i].sample_dist = Arc::new(sample_dist);
        self.segments[i].sample_tangents = Arc::new(sample_tangents);
        self.segments[i].length = length;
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
mod terrain_follow_tests;

//! Cut-and-fill earthworks that fit the terrain to the roads: a level bed under
//! each road, then even banks back to the natural ground. Fixed-height roads
//! (highways, decks) only cut: ground above them is lowered, never filled.
//!
//! Each segment's footprint is cached, so a road change only recomputes the
//! segments whose design moved and the terrain chunks they cover.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::{Hash, Hasher};

use super::{
    path_length, path_points, CurveType, ElevationMode, RoadProfile, RoadSegment, Roads,
    GRADE_SEPARATION_M,
};
use super::grading::FOLLOW_ROAD_MAX_GRADE;
use crate::terrain::Terrain;

/// Gap between the finished road bed and the road's design height.
const ROAD_BED_CLEARANCE: f32 = 0.05;
/// Rise over run of cut and fill banks (1:1.5).
const BANK_SLOPE: f32 = 1.0 / 1.5;
/// Wide enough for a 64 m deep cut; banks are only as wide as the relief needs.
const MAX_BANK_WIDTH: f32 = 96.0;
const BANK_SEARCH_STEP: f32 = 8.0;
const STATION_SPACING: f32 = 2.0;

/// Road bed level proposed for one terrain vertex.
#[derive(Clone, Copy)]
struct Bed {
    /// The vertex lies past the end of the stretch rather than alongside it.
    capped: bool,
    distance: f32,
    height: f32,
}

impl Bed {
    /// Stretches running alongside beat end caps, and the lowest of them wins
    /// so overlapping beds (bend insides) never rise through a road.
    fn overrides(&self, other: &Self) -> bool {
        match (self.capped, other.capped) {
            (false, false) => self.height < other.height,
            (true, true) => (self.distance, self.height) < (other.distance, other.height),
            (capped, _) => !capped,
        }
    }
}

/// What one or more road stretches ask of a terrain vertex.
#[derive(Clone, Copy)]
struct Shape {
    bed: Option<Bed>,
    /// Highest the ground may stand under a road that only cuts.
    ceiling: f32,
    /// Allowed height range imposed by the banks.
    low: f32,
    high: f32,
}

impl Default for Shape {
    fn default() -> Self {
        Shape {
            bed: None,
            ceiling: f32::INFINITY,
            low: f32::NEG_INFINITY,
            high: f32::INFINITY,
        }
    }
}

impl Shape {
    fn add_bed(&mut self, bed: Bed) {
        if self.bed.is_none_or(|current| bed.overrides(&current)) {
            self.bed = Some(bed);
        }
    }

    fn merge(&mut self, other: &Shape) {
        if let Some(bed) = other.bed {
            self.add_bed(bed);
        }
        self.ceiling = self.ceiling.min(other.ceiling);
        self.low = self.low.max(other.low);
        self.high = self.high.min(other.high);
    }

    /// Graded raw height of a vertex whose natural raw height is `natural`.
    fn apply(&self, natural: f32) -> f32 {
        let units = |height: f32| (height / crate::HEIGHT_UNIT).clamp(0.0, u16::MAX as f32);
        if let Some(bed) = self.bed {
            return units(bed.height.min(self.ceiling));
        }
        let ground = natural * crate::HEIGHT_UNIT;
        let height = if self.low <= self.high {
            ground.clamp(self.low, self.high)
        } else {
            (self.low + self.high) * 0.5
        };
        let height = height.min(self.ceiling);
        if (height - ground).abs() > 1e-4 {
            units(height)
        } else {
            natural
        }
    }
}

/// The design inputs of one segment's earthworks.
struct Design {
    stations: Vec<([f32; 2], f32)>,
    left_edge: f32,
    right_edge: f32,
    cut_only: bool,
}

/// Lowers stations in a sag, where the terrain's triangles would otherwise
/// span the dip and rise through the road.
fn dip_under_sags(stations: &mut [([f32; 2], f32)]) {
    let heights: Vec<f32> = stations.iter().map(|station| station.1).collect();
    let last = heights.len() - 1;
    for (i, station) in stations.iter_mut().enumerate() {
        // Symmetric reach, so a plain slope never reads as a sag at its ends.
        let reach = i.min(last - i).min(2);
        let around = heights[i - reach] + heights[i + reach];
        station.1 -= (around * 0.5 - heights[i]).max(0.0);
    }
}

type Cells = Vec<((u32, u32), Shape)>;

struct Footprint {
    signature: u64,
    chunks: BTreeMap<usize, Cells>,
}

/// Incrementally applies road earthworks to a terrain.
#[derive(Default)]
pub struct RoadGrader {
    terrain_id: u64,
    segments: HashMap<u32, Footprint>,
    by_chunk: HashMap<usize, BTreeSet<u32>>,
    natural_seen: HashMap<usize, u32>,
}

impl RoadGrader {
    /// Bring the terrain up to date with the roads, touching only the chunks
    /// affected by what changed since the previous call.
    pub fn sync(&mut self, roads: &Roads, terrain: &mut Terrain) {
        if terrain.cols < 2 || terrain.rows < 2 || terrain.cell_size <= 0.0 {
            return;
        }
        let mut dirty = BTreeSet::new();
        if self.terrain_id != terrain.instance_id {
            *self = RoadGrader {
                terrain_id: terrain.instance_id,
                natural_seen: terrain.natural_chunk_revisions.clone(),
                ..Default::default()
            };
            dirty = terrain.graded_chunks();
        }
        for (&chunk, &now) in &terrain.natural_chunk_revisions {
            if self.natural_seen.insert(chunk, now) != Some(now) {
                dirty.insert(chunk);
            }
        }

        let mut present = BTreeSet::new();
        for segment in &roads.segments {
            let Some(design) = roads.earthwork_design(segment, terrain) else {
                continue;
            };
            present.insert(segment.id);
            let signature = design.signature(terrain);
            if self
                .segments
                .get(&segment.id)
                .is_some_and(|footprint| footprint.signature == signature)
            {
                continue;
            }
            self.remove(segment.id, &mut dirty);
            let chunks = design.earthworks(terrain);
            for &chunk in chunks.keys() {
                dirty.insert(chunk);
                self.by_chunk.entry(chunk).or_default().insert(segment.id);
            }
            self.segments
                .insert(segment.id, Footprint { signature, chunks });
        }
        let removed: Vec<u32> = self
            .segments
            .keys()
            .filter(|id| !present.contains(id))
            .copied()
            .collect();
        for id in removed {
            self.remove(id, &mut dirty);
        }

        for chunk in dirty {
            let mut shapes: HashMap<(u32, u32), Shape> = HashMap::new();
            for id in self.by_chunk.get(&chunk).into_iter().flatten() {
                for (cell, shape) in &self.segments[id].chunks[&chunk] {
                    shapes.entry(*cell).or_default().merge(shape);
                }
            }
            terrain.grade_chunk(chunk, |x, y, natural| {
                shapes
                    .get(&(x, y))
                    .map_or(natural, |shape| shape.apply(natural))
            });
        }
    }

    fn remove(&mut self, segment_id: u32, dirty: &mut BTreeSet<usize>) {
        let Some(footprint) = self.segments.remove(&segment_id) else {
            return;
        };
        for chunk in footprint.chunks.keys() {
            dirty.insert(*chunk);
            if let Some(ids) = self.by_chunk.get_mut(chunk) {
                ids.remove(&segment_id);
            }
        }
    }
}

impl Roads {
    fn earthwork_design(&self, segment: &RoadSegment, terrain: &Terrain) -> Option<Design> {
        if segment.length <= 0.0 {
            return None;
        }
        let profile = self.get_profile(segment.profile_id)?;
        let count = (segment.length / STATION_SPACING).ceil().max(1.0) as usize;
        let mut stations: Vec<_> = (0..=count)
            .map(|i| {
                let distance = segment.length * i as f32 / count as f32;
                (
                    self.centerline_at(segment.id, distance).0,
                    self.height_at_distance(segment.id, distance, terrain),
                )
            })
            .collect();
        dip_under_sags(&mut stations);
        Some(Design {
            cut_only: matches!(segment.elevation, ElevationMode::Fixed { .. }),
            stations,
            left_edge: profile.cross_section_on(0).sidewalk_outer.max(0.0),
            right_edge: (-profile.cross_section_on(1).sidewalk_outer).max(0.0),
        })
    }
}

/// Ground a road may lose under a higher neighbour before it counts as undercut.
const UNDERCUT_TOLERANCE: f32 = 1.0;

/// Distance from `at` to a sampled line, and how far along it (0 to 1) that is.
fn nearest(line: &[[f32; 2]], at: [f32; 2]) -> (f32, f32) {
    let mut best = (f32::INFINITY, 0.0);
    for (i, pair) in line.windows(2).enumerate() {
        let chord = [pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]];
        let offset = [at[0] - pair[0][0], at[1] - pair[0][1]];
        let squared = (chord[0] * chord[0] + chord[1] * chord[1]).max(1e-10);
        let t = ((offset[0] * chord[0] + offset[1] * chord[1]) / squared).clamp(0.0, 1.0);
        let distance = (offset[0] - chord[0] * t).hypot(offset[1] - chord[1] * t);
        if distance < best.0 {
            best = (distance, (i as f32 + t) / (line.len() - 1) as f32);
        }
    }
    best
}

impl Roads {
    /// Whether a new road and an unjoined one would pass one under the other
    /// with the lower one's cutting removing the ground beneath the upper.
    /// `heights` is `None` for a new road that follows the ground; building a
    /// bridge over an existing road is never an undercut.
    pub(crate) fn undercuts(
        &self,
        from: [f32; 2],
        to: [f32; 2],
        profile: &RoadProfile,
        curve: Option<&CurveType>,
        heights: Option<[f32; 2]>,
        terrain: &Terrain,
    ) -> bool {
        let steps = (path_length(from, to, curve) / STATION_SPACING).ceil().clamp(1.0, 2000.0);
        let line = path_points(from, to, curve, steps as usize);
        let half = |profile: &RoadProfile| {
            profile.cross_section_on(0).sidewalk_outer.max(
                -profile.cross_section_on(1).sidewalk_outer,
            )
        };
        let shoulder = terrain.cell_size * std::f32::consts::SQRT_2;
        let new_height = |along: f32, at: [f32; 2]| match heights {
            Some([a, b]) => a + (b - a) * along,
            None => terrain.natural_height_at(at[0], at[1]),
        };
        // A ceiling `gap` metres to the side of a road at `low` clears `high`.
        let removes = |low: f32, high: f32, gap: f32, edge: f32| {
            let outside = (gap - edge - shoulder).max(0.0);
            outside <= MAX_BANK_WIDTH
                && high - (low - ROAD_BED_CLEARANCE + outside * BANK_SLOPE) > UNDERCUT_TOLERANCE
        };
        // No bank reaches past this box, so roads outside it cannot matter.
        let widest = self.profiles.iter().map(half).fold(half(profile), f32::max);
        let reach = widest + shoulder + MAX_BANK_WIDTH + STATION_SPACING;
        let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
        for point in &line {
            for axis in 0..2 {
                min[axis] = min[axis].min(point[axis] - reach);
                max[axis] = max[axis].max(point[axis] + reach);
            }
        }

        self.segment_ids_in_aabb(min, max).into_iter().any(|id| {
            let Some(segment) = self.get_segment(id) else {
                return false;
            };
            let cuts = matches!(segment.elevation, ElevationMode::Fixed { .. });
            // Only a fixed road cuts under others; a ground road can lose ground.
            if heights.is_none() && !cuts {
                return false;
            }
            let Some(other) = self.get_profile(segment.profile_id) else {
                return false;
            };
            let count = (segment.length / STATION_SPACING).ceil().max(1.0) as usize;
            let mut stations = Vec::new();
            for i in 0..=count {
                let distance = segment.length * i as f32 / count as f32;
                let at = self.centerline_at(segment.id, distance).0;
                if (0..2).any(|axis| at[axis] < min[axis] || at[axis] > max[axis]) {
                    continue;
                }
                let (gap, along) = nearest(&line, at);
                let theirs = self.height_at_distance(segment.id, distance, terrain);
                let mine = new_height(along, line[(along * steps).round() as usize]);
                let along = along * steps * STATION_SPACING;
                stations.push((distance, along, gap, mine, theirs));
            }
            // Roads that meet at a shared level are joined, not crossed. The
            // ground road of the two then ramps to the other's height there.
            let meetings: Vec<_> = stations
                .iter()
                .filter(|(_, _, gap, mine, theirs)| {
                    *gap < STATION_SPACING && (mine - theirs).abs() < GRADE_SEPARATION_M
                })
                .collect();
            let pad = half(profile) + half(other) + shoulder;
            let ramped = |height: f32, met: f32, run: f32| {
                height.min(met + (run - pad).max(0.0) * FOLLOW_ROAD_MAX_GRADE)
            };
            stations.iter().any(|&(distance, along, gap, mine, theirs)| {
                if heights.is_some() {
                    // The new road cuts under a ground road.
                    let theirs = meetings.iter().fold(theirs, |height, met| {
                        ramped(height, met.3, (met.0 - distance).abs())
                    });
                    !cuts && removes(mine, theirs, gap, half(profile))
                } else {
                    // An existing cutting removes the ground a new one needs.
                    let mine = meetings.iter().fold(mine, |height, met| {
                        ramped(height, met.4, (met.1 - along).abs())
                    });
                    cuts && removes(theirs, mine, gap, half(other))
                }
            })
        })
    }
}

impl Design {
    /// Widest distance from the centreline that the earthworks can read.
    fn max_reach(&self, terrain: &Terrain) -> f32 {
        // Every triangle touching the road must have all corners on the bed.
        let shoulder = terrain.cell_size * std::f32::consts::SQRT_2;
        self.left_edge.max(self.right_edge) + shoulder + MAX_BANK_WIDTH
    }

    /// Changes whenever the earthworks could: the design itself, or the
    /// natural ground within reach of it.
    fn signature(&self, terrain: &Terrain) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        self.cut_only.hash(&mut hasher);
        self.left_edge.to_bits().hash(&mut hasher);
        self.right_edge.to_bits().hash(&mut hasher);
        let (mut min, mut max) = ([f32::MAX; 2], [f32::MIN; 2]);
        for &(point, height) in &self.stations {
            point.map(f32::to_bits).hash(&mut hasher);
            // Millimetres, so solver noise from distant edits is ignored.
            ((height * 1000.0).round() as i64).hash(&mut hasher);
            for axis in 0..2 {
                min[axis] = min[axis].min(point[axis]);
                max[axis] = max[axis].max(point[axis]);
            }
        }
        let reach = self.max_reach(terrain);
        let vertex = |world: f32, axis: usize, count: u32| {
            ((world - terrain.origin[axis]) / terrain.cell_size).clamp(0.0, (count - 1) as f32)
                as u32
        };
        let first = terrain.owning_chunk(
            vertex(min[0] - reach, 0, terrain.cols),
            vertex(min[1] - reach, 1, terrain.rows),
        );
        let last = terrain.owning_chunk(
            vertex(max[0] + reach, 0, terrain.cols),
            vertex(max[1] + reach, 1, terrain.rows),
        );
        let stride = terrain.chunks_x() as usize;
        for y in first / stride..=last / stride {
            for x in first % stride..=last % stride {
                terrain
                    .natural_chunk_revisions
                    .get(&(y * stride + x))
                    .hash(&mut hasher);
            }
        }
        hasher.finish()
    }

    /// Cells each stretch of the segment wants moved, grouped by owning chunk.
    fn earthworks(&self, terrain: &Terrain) -> BTreeMap<usize, Cells> {
        let shoulder = terrain.cell_size * std::f32::consts::SQRT_2;
        let core = self.left_edge.max(self.right_edge) + shoulder;
        let cell = |world: f32, origin: f32, count: u32| {
            ((world - origin) / terrain.cell_size).clamp(0.0, (count - 1) as f32)
        };
        let mut shapes: HashMap<(u32, u32), Shape> = HashMap::new();

        for pair in self.stations.windows(2) {
            let ((p0, h0), (p1, h1)) = (pair[0], pair[1]);
            let chord = [p1[0] - p0[0], p1[1] - p0[1]];
            let length_squared = chord[0] * chord[0] + chord[1] * chord[1];
            if length_squared <= 1e-10 {
                continue;
            }

            // Size the search to the tallest bank this stretch can need.
            let probe = core + 16.0;
            let inverse = length_squared.sqrt().recip();
            let normal = [-chord[1] * inverse, chord[0] * inverse];
            let relief = [-probe, -core, 0.0, core, probe]
                .iter()
                .map(|offset| {
                    let ground = terrain
                        .natural_height_at(p0[0] + normal[0] * offset, p0[1] + normal[1] * offset);
                    (ground - h0).abs()
                })
                .fold(0.0, f32::max);
            let mut bank = (relief / BANK_SLOPE + 2.0 * terrain.cell_size).min(MAX_BANK_WIDTH);
            // Ground that keeps rising beyond the probes would end in a wall.
            while bank < MAX_BANK_WIDTH
                && [-1.0, 1.0].iter().any(|side| {
                    let offset = side * (core + bank);
                    let ground = terrain
                        .natural_height_at(p0[0] + normal[0] * offset, p0[1] + normal[1] * offset);
                    (ground - h0).abs() > bank * BANK_SLOPE
                })
            {
                bank = (bank + BANK_SEARCH_STEP).min(MAX_BANK_WIDTH);
            }
            let reach = core + bank;

            let min_x = cell(p0[0].min(p1[0]) - reach, terrain.origin[0], terrain.cols);
            let max_x = cell(p0[0].max(p1[0]) + reach, terrain.origin[0], terrain.cols);
            let min_y = cell(p0[1].min(p1[1]) - reach, terrain.origin[1], terrain.rows);
            let max_y = cell(p0[1].max(p1[1]) + reach, terrain.origin[1], terrain.rows);
            for y in min_y.floor() as u32..=max_y.ceil() as u32 {
                let world_z = terrain.origin[1] + y as f32 * terrain.cell_size;
                for x in min_x.floor() as u32..=max_x.ceil() as u32 {
                    let world_x = terrain.origin[0] + x as f32 * terrain.cell_size;
                    let offset = [world_x - p0[0], world_z - p0[1]];
                    let along = (offset[0] * chord[0] + offset[1] * chord[1]) / length_squared;
                    let t = along.clamp(0.0, 1.0);
                    let distance = (offset[0] - chord[0] * t).hypot(offset[1] - chord[1] * t);
                    if distance > reach {
                        continue;
                    }
                    let on_left = offset[0] * normal[0] + offset[1] * normal[1] >= 0.0;
                    let capped = (along - t).abs() > 1e-4;
                    // Dead-end turnarounds sweep the wider side around.
                    let edge = if capped {
                        self.left_edge.max(self.right_edge)
                    } else if on_left {
                        self.left_edge
                    } else {
                        self.right_edge
                    };
                    let outside = (distance - edge - shoulder).max(0.0);
                    let height = h0 + (h1 - h0) * t - ROAD_BED_CLEARANCE;
                    let shape = shapes.entry((x, y)).or_default();
                    if self.cut_only {
                        shape.ceiling = shape.ceiling.min(height + outside * BANK_SLOPE);
                    } else if outside <= 0.0 {
                        shape.add_bed(Bed {
                            capped,
                            distance,
                            height,
                        });
                    } else {
                        let spread = outside * BANK_SLOPE;
                        shape.low = shape.low.max(height - spread);
                        shape.high = shape.high.min(height + spread);
                    }
                }
            }
        }

        let mut chunks: BTreeMap<usize, Cells> = BTreeMap::new();
        for ((x, y), shape) in shapes {
            chunks
                .entry(terrain.owning_chunk(x, y))
                .or_default()
                .push(((x, y), shape));
        }
        chunks
    }
}

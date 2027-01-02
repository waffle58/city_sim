//! Terrain-aware vertical road design. Heights are solved over the whole network
//! so grades stay continuous through nodes; `earthworks` fits the ground to it.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

use super::{ElevationMode, FollowHeightProfile, RoadSegment, Roads};
use crate::terrain::Terrain;

pub(super) const FOLLOW_ROAD_MAX_GRADE: f32 = 0.12;
pub(super) const SAMPLE_SPACING: f32 = 2.0;
/// Standard deviation, in metres, of the longitudinal smoothing.
const SMOOTHING_LENGTH: f32 = 16.0;

#[derive(Default)]
struct Graph {
    heights: Vec<f32>,
    /// Set by fixed-elevation roads; nothing may move these.
    fixed: Vec<bool>,
    /// Held on the ground while smoothing, but still subject to the max grade.
    anchored: Vec<bool>,
    links: Vec<Vec<(usize, f32)>>,
}

impl Graph {
    fn push(&mut self, height: f32, fixed: bool, anchored: bool) -> usize {
        self.heights.push(height);
        self.fixed.push(fixed);
        self.anchored.push(anchored);
        self.links.push(Vec::new());
        self.heights.len() - 1
    }

    fn link(&mut self, a: usize, b: usize, length: f32) {
        if a != b {
            self.links[a].push((b, length));
            self.links[b].push((a, length));
        }
    }

    fn smooth(&mut self, iterations: usize) {
        let mut next = self.heights.clone();
        for _ in 0..iterations {
            for (i, links) in self.links.iter().enumerate() {
                if self.fixed[i] || self.anchored[i] || links.is_empty() {
                    continue;
                }
                let (sum, weight) = links.iter().fold((0.0, 0.0), |(sum, weight), &(j, len)| {
                    let w = 1.0 / len.max(0.25);
                    (sum + self.heights[j] * w, weight + w)
                });
                next[i] = (self.heights[i] + sum / weight) * 0.5;
            }
            self.heights.copy_from_slice(&next);
        }
    }

    /// Replace the heights with the mean of the tightest grade-limited surfaces
    /// above and below them, which shares the correction between cut and fill.
    fn limit_grade(&mut self, max_grade: f32) {
        // First into reach of the fixed heights. A free height out of reach
        // would pull the mean at a fixed vertex off it, leaving a step there.
        let lowest = self.envelope(max_grade, 1.0, true);
        let highest = self.envelope(max_grade, -1.0, true);
        for i in 0..self.heights.len() {
            if !self.fixed[i] {
                self.heights[i] = if lowest[i] <= highest[i] {
                    self.heights[i].clamp(lowest[i], highest[i])
                } else {
                    (lowest[i] + highest[i]) * 0.5
                };
            }
        }
        let upper = self.envelope(max_grade, 1.0, false);
        let lower = self.envelope(max_grade, -1.0, false);
        for i in 0..self.heights.len() {
            if !self.fixed[i] {
                self.heights[i] = (upper[i] + lower[i]) * 0.5;
            }
        }
    }

    /// `sign` 1 gives max(h_j - g*distance); -1 gives min(h_j + g*distance).
    /// Over the fixed vertices only, it is infinite where none is connected.
    fn envelope(&self, max_grade: f32, sign: f32, fixed_only: bool) -> Vec<f32> {
        #[derive(PartialEq)]
        struct Entry(f32, usize);
        impl Eq for Entry {}
        impl Ord for Entry {
            fn cmp(&self, other: &Self) -> Ordering {
                self.0.total_cmp(&other.0).then(self.1.cmp(&other.1))
            }
        }
        impl PartialOrd for Entry {
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                Some(self.cmp(other))
            }
        }

        let counts = |i: usize| self.fixed[i] || !fixed_only;
        let mut best: Vec<f32> = (self.heights.iter().enumerate())
            .map(|(i, h)| if counts(i) { h * sign } else { f32::NEG_INFINITY })
            .collect();
        let mut open: BinaryHeap<Entry> = (best.iter().enumerate())
            .filter(|&(i, _)| counts(i))
            .map(|(i, &h)| Entry(h, i))
            .collect();
        while let Some(Entry(height, i)) = open.pop() {
            if height < best[i] {
                continue;
            }
            for &(j, length) in &self.links[i] {
                let candidate = height - max_grade * length;
                if candidate > best[j] + 1e-5 {
                    best[j] = candidate;
                    open.push(Entry(candidate, j));
                }
            }
        }
        best.iter().map(|h| h * sign).collect()
    }
}

impl Roads {
    /// Design heights (before profile offsets) for every terrain-following
    /// segment.
    pub(super) fn solve_follow_profiles(
        &self,
        terrain: &Terrain,
    ) -> HashMap<u32, FollowHeightProfile> {
        let mut graph = Graph::default();
        let mut node_vertices: HashMap<u32, usize> = HashMap::new();
        let mut junction_trims: HashMap<(u32, u32), f32> = HashMap::new();

        for node in &self.nodes {
            let neighbors = self.neighbors(node.id);
            if neighbors.is_empty() {
                continue;
            }
            // Fixed roads dictate the height of any node they touch.
            let fixed = neighbors.iter().find_map(|&(_, id)| {
                let segment = self.get_segment(id)?;
                match segment.elevation {
                    ElevationMode::Fixed { a, b } => Some(if segment.a == node.id { a } else { b }),
                    ElevationMode::Follow => None,
                }
            });
            let height =
                fixed.unwrap_or_else(|| terrain.natural_height_at(node.pos[0], node.pos[1]));
            // Dead ends meet the ground; through nodes are free to move.
            let vertex = graph.push(height, fixed.is_some(), neighbors.len() == 1);
            node_vertices.insert(node.id, vertex);
            if neighbors.len() >= 3 {
                for &(_, segment_id) in &neighbors {
                    if let Some(trim) = self.junction_trim_distance(node.id, segment_id) {
                        junction_trims.insert((node.id, segment_id), trim);
                    }
                }
            }
        }

        let mut chains: Vec<(u32, f32, Vec<usize>)> = Vec::new();
        for segment in &self.segments {
            if !matches!(segment.elevation, ElevationMode::Follow) || segment.length <= 1e-5 {
                continue;
            }
            let (Some(&start), Some(&end)) =
                (node_vertices.get(&segment.a), node_vertices.get(&segment.b))
            else {
                continue;
            };
            let count = (segment.length / SAMPLE_SPACING).ceil().max(1.0) as usize;
            let step = segment.length / count as f32;
            let trim = |node| {
                junction_trims
                    .get(&(node, segment.id))
                    .copied()
                    .unwrap_or(0.0)
            };
            let (start_flat, end_flat) = (trim(segment.a), segment.length - trim(segment.b));
            let mut vertices = Vec::with_capacity(count + 1);
            vertices.push(start);
            for i in 1..count {
                let distance = step * i as f32;
                // Samples inside a junction share its height, giving a flat pad.
                let vertex = if distance <= start_flat {
                    start
                } else if distance >= end_flat {
                    end
                } else {
                    graph.push(self.ground_under(segment, distance, terrain), false, false)
                };
                vertices.push(vertex);
            }
            vertices.push(end);
            for pair in vertices.windows(2) {
                graph.link(pair[0], pair[1], step);
            }
            chains.push((segment.id, step, vertices));
        }

        // Lazy diffusion spreads a variance of spacing²/2 per iteration.
        graph.smooth(2 * (SMOOTHING_LENGTH / SAMPLE_SPACING).powi(2) as usize);
        graph.limit_grade(FOLLOW_ROAD_MAX_GRADE);
        // Round off the grade breaks the limiter introduces.
        graph.smooth(12);
        graph.limit_grade(FOLLOW_ROAD_MAX_GRADE);

        chains
            .into_iter()
            .map(|(id, step, vertices)| {
                let heights = vertices.into_iter().map(|v| graph.heights[v]).collect();
                (id, FollowHeightProfile { step, heights })
            })
            .collect()
    }

    /// Mean natural height across the road, so side slopes balance cut and fill.
    fn ground_under(&self, segment: &RoadSegment, distance: f32, terrain: &Terrain) -> f32 {
        let (center, tangent) = self.centerline_at(segment.id, distance);
        let half = self
            .get_profile(segment.profile_id)
            .map_or(0.0, |p| p.width * 0.5);
        [-half, 0.0, half]
            .iter()
            .map(|offset| {
                terrain.natural_height_at(
                    center[0] - tangent[1] * offset,
                    center[1] + tangent[0] * offset,
                )
            })
            .sum::<f32>()
            / 3.0
    }
}
